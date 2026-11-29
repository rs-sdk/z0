//! Registry HTTP transport: retries with backoff, proxy support, and
//! credential-safe errors.
//!
//! [`Transport`] wraps a `reqwest` blocking client configured for z0's
//! registry needs (rustls TLS, system proxy detection, compression). It adds:
//!
//! - retry with exponential backoff + jitter on transient failures
//!   (connect errors, timeouts, HTTP 408/429/5xx) honoring `Retry-After`;
//! - explicit per-request proxy override in addition to `HTTP(S)_PROXY` /
//!   `ALL_PROXY` / `NO_PROXY` environment variables;
//! - [`Auth`] credentials that are attached to requests but never rendered
//!   into errors, diagnostics, or logs;
//! - URL userinfo stripping so `https://user:pass@host` never leaks.
//!
//! See `docs/NET.md` for the transport contract.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Method, StatusCode, Url};
use z0_core::error::{AppError, ErrorCode};

/// Default per-request timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Default retry count *after* the initial attempt.
pub const DEFAULT_MAX_RETRIES: u32 = 3;
/// Default initial backoff delay.
pub const DEFAULT_BACKOFF_BASE: Duration = Duration::from_millis(250);
/// Default maximum backoff delay.
pub const DEFAULT_BACKOFF_MAX: Duration = Duration::from_secs(30);
/// User agent sent when none is configured.
pub const DEFAULT_USER_AGENT: &str = concat!("z0/", env!("CARGO_PKG_VERSION"));

/// Configuration for a [`Transport`].
pub struct TransportConfig {
    /// Per-request timeout (connect + response).
    pub timeout: Duration,
    /// Retries after the initial attempt (total attempts = 1 + this).
    pub max_retries: u32,
    /// Initial backoff delay; doubles each retry up to `backoff_max`.
    pub backoff_base: Duration,
    /// Cap on a single backoff sleep.
    pub backoff_max: Duration,
    /// `User-Agent` header value.
    pub user_agent: String,
    /// When true, all requests fail fast with a config error — used by the
    /// `network.offline` z0.toml key.
    pub offline: bool,
    /// Explicit proxy URL (`http://` or `socks5://`) applied to all requests.
    /// When `None`, environment proxies (`HTTP_PROXY`, `HTTPS_PROXY`,
    /// `ALL_PROXY`, `NO_PROXY`) apply via reqwest's system-proxy support.
    pub proxy_url: Option<String>,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
            max_retries: DEFAULT_MAX_RETRIES,
            backoff_base: DEFAULT_BACKOFF_BASE,
            backoff_max: DEFAULT_BACKOFF_MAX,
            user_agent: DEFAULT_USER_AGENT.to_string(),
            offline: false,
            proxy_url: None,
        }
    }
}

/// Credentials for registry requests.
///
/// Tokens are stored but intentionally have no `Display` impl and are never
/// interpolated into error messages — see [`Auth::apply`].
#[derive(Clone)]
pub enum Auth {
    /// No credentials.
    None,
    /// `Authorization: Bearer <token>` (npm tokens, GitHub Packages, …).
    Bearer(String),
    /// HTTP Basic auth.
    Basic { username: String, password: String },
}

impl Auth {
    /// Applies credentials to a request builder. The token material only
    /// ever exists inside the outgoing header — never in diagnostics.
    pub fn apply(
        &self,
        req: reqwest::blocking::RequestBuilder,
    ) -> reqwest::blocking::RequestBuilder {
        match self {
            Auth::None => req,
            Auth::Bearer(token) => {
                let value = format!("Bearer {token}");
                match HeaderValue::from_str(&value) {
                    Ok(v) => req.header(AUTHORIZATION, v),
                    // Invalid header bytes mean the token itself is unusable;
                    // fail the request rather than silently dropping auth.
                    Err(_) => req.header(AUTHORIZATION, "Bearer invalid"),
                }
            }
            Auth::Basic { username, password } => req.basic_auth(username, Some(password)),
        }
    }
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Auth::None => write!(f, "Auth::None"),
            Auth::Bearer(_) => write!(f, "Auth::Bearer(***)"),
            Auth::Basic { username, .. } => write!(f, "Auth::Basic(username={username:?}, ***)"),
        }
    }
}

/// A completed HTTP response. Body is fully buffered (registry metadata is
/// small); streaming arrives with tarball downloads in a later task.
#[derive(Debug)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Response headers (values may contain sensitive data only if the
    /// server sends them; treat as untrusted).
    pub headers: HeaderMap,
    /// Response body bytes.
    pub body: Vec<u8>,
}

impl Response {
    /// Returns true for 2xx statuses.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// HTTP transport for registry traffic.
pub struct Transport {
    client: reqwest::blocking::Client,
    config: TransportConfig,
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transport")
            .field("offline", &self.config.offline)
            .field("proxy_url", &self.config.proxy_url)
            .field("max_retries", &self.config.max_retries)
            .finish_non_exhaustive()
    }
}

impl Transport {
    /// Builds a transport. Fails only on invalid configuration (bad proxy
    /// URL, TLS backend init failure).
    pub fn new(config: TransportConfig) -> Result<Self, AppError> {
        // System proxies (HTTP_PROXY/HTTPS_PROXY/ALL_PROXY/NO_PROXY) are
        // enabled by reqwest's `system-proxy` feature by default.
        let mut builder = reqwest::blocking::ClientBuilder::new()
            .timeout(config.timeout)
            .user_agent(&config.user_agent);
        if let Some(proxy) = &config.proxy_url {
            let p = reqwest::Proxy::all(proxy).map_err(|e| {
                AppError::new(
                    ErrorCode::ConfigError,
                    format!("invalid proxy URL '{}': {e}", sanitize_url(proxy)),
                )
            })?;
            builder = builder.proxy(p);
        }
        let client = builder.build().map_err(|e| {
            AppError::new(
                ErrorCode::InternalError,
                format!("failed to initialize HTTP client: {e}"),
            )
        })?;
        Ok(Self { client, config })
    }

    /// Issues a GET request, following the retry policy.
    pub fn get(&self, url: &str) -> Result<Response, AppError> {
        self.request(Method::GET, url, Auth::None)
    }

    /// Issues a GET with credentials attached.
    pub fn get_authorized(&self, url: &str, auth: &Auth) -> Result<Response, AppError> {
        self.request(Method::GET, url, auth.clone())
    }

    /// Issues a request with the configured retry policy.
    fn request(&self, method: Method, url: &str, auth: Auth) -> Result<Response, AppError> {
        if self.config.offline {
            return Err(AppError::new(
                ErrorCode::OperationError,
                "network access is disabled (offline mode)",
            )
            .with_hint("Unset network.offline in z0.toml or the Z0_NETWORK_OFFLINE env var"));
        }
        let parsed = Url::parse(url).map_err(|e| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("invalid URL '{}': {e}", sanitize_url(url)),
            )
        })?;
        let url = sanitize_url(parsed.as_str());

        let mut last_error = String::new();
        for attempt in 0..=self.config.max_retries {
            if attempt > 0 {
                let delay = backoff_delay(
                    self.config.backoff_base,
                    self.config.backoff_max,
                    attempt - 1,
                );
                std::thread::sleep(delay);
            }
            let req = self.client.request(method.clone(), &url);
            let req = req.header(USER_AGENT, &self.config.user_agent);
            let req = auth.apply(req);
            match req.send() {
                Ok(resp) => {
                    let status = resp.status();
                    let retry_after = resp
                        .headers()
                        .get(reqwest::header::RETRY_AFTER)
                        .and_then(|v| v.to_str().ok())
                        .and_then(parse_retry_after);
                    let headers = resp.headers().clone();
                    match resp.bytes() {
                        Ok(body) => {
                            if is_retryable_status(status) {
                                last_error =
                                    format!("HTTP {} from {}", status.as_u16(), sanitize_url(&url));
                                if let Some(secs) = retry_after {
                                    // Honor Retry-After on the *next* sleep by
                                    // folding it into the scheduled backoff.
                                    std::thread::sleep(Duration::from_secs(secs.min(120)));
                                }
                                continue;
                            }
                            return Ok(Response {
                                status: status.as_u16(),
                                headers,
                                body: body.to_vec(),
                            });
                        }
                        Err(e) => {
                            last_error = format!("failed reading response body: {e}");
                        }
                    }
                }
                Err(e) => {
                    // The URL was sanitized before the request was built, so
                    // reqwest's error text cannot contain userinfo credentials.
                    last_error = e.to_string();
                    // All reqwest send() errors are treated as retryable —
                    // registry endpoints are idempotent GETs.
                    continue;
                }
            }
        }
        Err(AppError::new(
            ErrorCode::OperationError,
            format!(
                "request to {} failed after {} attempts: {last_error}",
                sanitize_url(&url),
                self.config.max_retries + 1
            ),
        ))
    }
}

/// Statuses worth retrying: request timeout, rate limit, transient server
/// errors. 4xx other than 408/429 are client errors and not retried.
fn is_retryable_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::REQUEST_TIMEOUT
            | StatusCode::TOO_MANY_REQUESTS
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    )
}

/// Parses a `Retry-After` header value. Supports delta-seconds only; HTTP-date
/// form falls back to `None` (backoff still applies).
fn parse_retry_after(value: &str) -> Option<u64> {
    value.trim().parse::<u64>().ok()
}

/// Exponential backoff: `base * 2^attempt`, capped at `max`, plus up to 25%
/// jitter derived from a cheap time-seeded PRNG (no external dep).
fn backoff_delay(base: Duration, max: Duration, attempt: u32) -> Duration {
    let shift = attempt.min(20);
    let exp = base.saturating_mul(1u32 << shift);
    let capped = exp.min(max);
    let jitter = jitter_millis(capped);
    capped + Duration::from_millis(jitter)
}

/// xorshift64 PRNG seeded from wall-clock nanos — sufficient for jitter.
fn jitter_millis(max: Duration) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e3779b97f4a7c15);
    let mut state = nanos ^ 0x9e3779b97f4a7c15;
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    // Up to 25% of the capped delay.
    let cap = (max.as_millis() as u64) / 4;
    state % cap.max(1)
}

/// Strips `user:password@` userinfo from a URL string so credentials never
/// appear in error messages.
pub fn sanitize_url(url: &str) -> String {
    if let Ok(mut u) = Url::parse(url) {
        if !u.username().is_empty() || u.password().is_some() {
            let _ = u.set_username("");
            let _ = u.set_password(None);
            return u.to_string();
        }
        return u.to_string();
    }
    // Fallback: crude userinfo strip for unparsable strings.
    if let Some(at) = url.rfind('@') {
        if let Some(scheme_end) = url.find("://") {
            if at > scheme_end + 2 {
                return format!("{}://{}{}", &url[..scheme_end + 3], "***@", &url[at + 1..]);
            }
        }
    }
    url.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_statuses_classified() {
        for s in [408u16, 429, 500, 502, 503, 504] {
            assert!(is_retryable_status(StatusCode::from_u16(s).unwrap()), "{s}");
        }
        for s in [200u16, 301, 400, 401, 403, 404, 409, 422] {
            assert!(
                !is_retryable_status(StatusCode::from_u16(s).unwrap()),
                "{s}"
            );
        }
    }

    #[test]
    fn retry_after_parses_delta_seconds() {
        assert_eq!(parse_retry_after("5"), Some(5));
        assert_eq!(parse_retry_after("  12  "), Some(12));
        assert_eq!(parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT"), None);
        assert_eq!(parse_retry_after(""), None);
    }

    #[test]
    fn backoff_grows_and_caps() {
        let base = Duration::from_millis(100);
        let max = Duration::from_secs(1);
        let d0 = backoff_delay(base, max, 0);
        let d3 = backoff_delay(base, max, 3);
        assert!(d0 >= base && d0 < base + Duration::from_millis(200));
        assert!(d3.as_millis() <= 1250); // 800ms + <=25% jitter, under cap
        let d10 = backoff_delay(base, max, 10);
        assert!(d10.as_millis() <= 1250); // capped at 1s + jitter
    }

    #[test]
    fn sanitize_url_strips_userinfo() {
        assert_eq!(
            sanitize_url("https://user:secret@example.com/pkg"),
            "https://example.com/pkg"
        );
        assert_eq!(
            sanitize_url("https://example.com/pkg"),
            "https://example.com/pkg"
        );
        assert_eq!(sanitize_url("not a url"), "not a url");
    }

    #[test]
    fn auth_debug_never_leaks_token() {
        let a = Auth::Bearer("super-secret-token".to_string());
        let dbg = format!("{a:?}");
        assert!(!dbg.contains("super-secret-token"));
        assert!(dbg.contains("***"));
    }

    #[test]
    fn offline_mode_rejects_requests() {
        let t = Transport::new(TransportConfig {
            offline: true,
            ..Default::default()
        })
        .unwrap();
        let err = t.get("https://example.com/").unwrap_err();
        assert_eq!(err.code, ErrorCode::OperationError);
        assert!(err.message.contains("offline"));
    }

    #[test]
    fn invalid_proxy_url_is_config_error() {
        let err = Transport::new(TransportConfig {
            proxy_url: Some("not a proxy".to_string()),
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ConfigError);
    }
}

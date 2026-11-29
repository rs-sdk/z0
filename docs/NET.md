# NET.md — Registry HTTP Transport Contract

`z0-net` is the shared HTTP transport for registry clients (npm, PyPI,
future ecosystems). It wraps `reqwest` (blocking) with rustls TLS and adds
z0's reliability and security policy. Crate: `crates/z0-net`.

This is transport only — registry semantics (metadata shapes, auth scopes,
rate limits) belong to `z0-registry`/resolver crates built on top.

## API

```rust
let transport = Transport::new(TransportConfig {
    timeout: Duration::from_secs(30),
    max_retries: 3,
    backoff_base: Duration::from_millis(250),
    backoff_max: Duration::from_secs(30),
    user_agent: "z0/0.1.0".into(),
    offline: false,
    proxy_url: None,
})?;

let resp = transport.get("https://registry.npmjs.org/lodash")?;
let resp = transport.get_authorized(url, &Auth::Bearer(token))?;
```

`Response { status, headers, body }` — body is fully buffered (registry
metadata is small). Tarball streaming arrives with download support.

## Retry policy

- Retried: transport errors (connect, timeout, body read), and statuses
  `408`, `429`, `500`, `502`, `503`, `504`.
- Not retried: other 4xx (client errors) and 3xx (reqwest follows redirects
  per its default policy).
- Backoff: `backoff_base * 2^attempt`, capped at `backoff_max`, plus up to
  25% jitter. `Retry-After` delta-seconds on retryable statuses is honored
  in addition to backoff (capped at 120 s).
- Total attempts = `1 + max_retries`. Exhaustion produces
  `OPERATION_ERROR` (exit 6) naming the sanitized URL and attempt count.

## Proxy support

Two layers, both supported:

1. **Environment** — reqwest's `system-proxy` feature honors
   `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY`
   (case-insensitive, comma-separated bypass list). This is the default.
2. **Explicit** — `TransportConfig::proxy_url` (`http://` or `socks5://`)
   overrides env detection for all requests. Invalid URLs fail at
   construction with `CONFIG_ERROR` (exit 3).

Verified by test: an explicit HTTP proxy receives the absolute-URI request
form (`GET http://host/path`).

## Credentials

- `Auth::Bearer(token)` → `Authorization: Bearer <token>`;
  `Auth::Basic{..}` → HTTP Basic. Applied per request via
  `get_authorized`.
- `Auth` has no token `Display`; `Debug` prints `***`.
- URLs are sanitized before requests are built: `user:pass@` userinfo is
  stripped, so reqwest error text cannot leak credentials.
- Token material never appears in `AppError` messages, diagnostics, or the
  JSON envelope. Errors name only the sanitized URL.

## TLS

rustls with `rustls-platform-verifier` (OS trust store) via the `rustls`
feature — no OpenSSL dependency. `native-tls` is intentionally not
enabled; revisit only with an ADR if a registry requires it.

## Offline mode

`TransportConfig::offline = true` (wired to the `network.offline` z0.toml
key and env override when config plumbing lands) fails every request
immediately with `OPERATION_ERROR` and a hint — no network I/O attempted.

## Error mapping

| Condition | `ErrorCode` | Exit |
|---|---|---|
| Invalid URL | `VALIDATION_ERROR` | 4 |
| Invalid proxy config | `CONFIG_ERROR` | 3 |
| Offline refusal, retries exhausted, transport failure | `OPERATION_ERROR` | 6 |
| Client build failure | `INTERNAL_ERROR` | 70 |

## Testing

`tests/transport.rs` runs against a scripted in-process HTTP/1.1 server —
no external services. Covered: status/headers/body, retry on 500/429,
`Retry-After`, retry exhaustion count, no-retry on 404, timeout retry,
Bearer header delivery, token non-leakage in errors, URL userinfo
sanitization, explicit proxy absolute-URI form, offline fast-fail.

//! Integration tests for `z0-net` against a hand-rolled local HTTP server.
//!
//! No external test deps: `TestServer` is a minimal HTTP/1.1 responder on
//! 127.0.0.1 that replays a scripted sequence of responses per connection.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use z0_core::error::ErrorCode;
use z0_net::{Auth, Transport, TransportConfig};

/// A scripted HTTP response.
#[derive(Clone)]
struct Canned {
    status: u16,
    reason: &'static str,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    /// Delay before responding (for timeout tests).
    delay: Duration,
}

impl Canned {
    fn ok(body: &str) -> Self {
        Self {
            status: 200,
            reason: "OK",
            headers: vec![],
            body: body.as_bytes().to_vec(),
            delay: Duration::ZERO,
        }
    }

    fn status(status: u16, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            headers: vec![],
            body: Vec::new(),
            delay: Duration::ZERO,
        }
    }

    fn header(mut self, k: &'static str, v: impl Into<String>) -> Self {
        self.headers.push((k, v.into()));
        self
    }

    fn delay(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }
}

/// Minimal HTTP/1.1 server: accepts connections on an ephemeral port and
/// replies with the scripted responses in order (last one repeats).
/// Each accepted request is reported over the returned channel as
/// `(request_line, headers)` for assertions.
struct TestServer {
    addr: String,
    requests: mpsc::Receiver<(String, Vec<String>)>,
    shutdown: mpsc::Sender<()>,
}

impl TestServer {
    fn start(script: Vec<Canned>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel::<(String, Vec<String>)>();
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();
        thread::spawn(move || {
            use std::sync::Arc;
            use std::sync::atomic::{AtomicUsize, Ordering};
            let script = Arc::new(script);
            let idx = Arc::new(AtomicUsize::new(0));
            for stream in listener.incoming() {
                if shutdown_rx.try_recv().is_ok() {
                    break;
                }
                let Ok(stream) = stream else { break };
                let script = Arc::clone(&script);
                let idx = Arc::clone(&idx);
                let tx = tx.clone();
                thread::spawn(move || {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(10)))
                        .unwrap();
                    let mut stream = stream;
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    // Read request line + headers (bodies not expected in tests).
                    let mut request_line = String::new();
                    if reader.read_line(&mut request_line).is_err() {
                        return;
                    }
                    let mut headers = Vec::new();
                    loop {
                        let mut line = String::new();
                        match reader.read_line(&mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                let t = line.trim_end();
                                if t.is_empty() {
                                    break;
                                }
                                headers.push(t.to_string());
                            }
                        }
                    }
                    let _ = tx.send((request_line.trim().to_string(), headers));
                    let i = idx.fetch_add(1, Ordering::SeqCst);
                    let canned = &script[i.min(script.len() - 1)];
                    thread::sleep(canned.delay);
                    let mut resp = format!(
                        "HTTP/1.1 {} {}\r\ncontent-length: {}\r\nconnection: close\r\n",
                        canned.status,
                        canned.reason,
                        canned.body.len()
                    );
                    for (k, v) in &canned.headers {
                        resp.push_str(&format!("{k}: {v}\r\n"));
                    }
                    resp.push_str("\r\n");
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.write_all(&canned.body);
                    let _ = stream.flush();
                });
            }
        });
        Self {
            addr,
            requests: rx,
            shutdown: shutdown_tx,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.addr, path)
    }

    /// Returns the next captured request, panicking on timeout.
    fn next_request(&self) -> (String, Vec<String>) {
        self.requests
            .recv_timeout(Duration::from_secs(10))
            .expect("timed out waiting for request")
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.shutdown.send(());
    }
}

fn transport() -> Transport {
    Transport::new(TransportConfig {
        timeout: Duration::from_secs(5),
        max_retries: 2,
        backoff_base: Duration::from_millis(1),
        backoff_max: Duration::from_millis(10),
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn get_returns_status_headers_and_body() {
    let server = TestServer::start(vec![
        Canned::ok("{\"name\":\"pkg\"}").header("content-type", "application/json"),
    ]);
    let t = transport();
    let resp = t.get(&server.url("/pkg")).unwrap();
    assert_eq!(resp.status, 200);
    assert!(resp.is_success());
    assert_eq!(resp.body, b"{\"name\":\"pkg\"}");
    assert_eq!(
        resp.headers.get("content-type").unwrap(),
        "application/json"
    );
}

#[test]
fn retries_on_500_then_succeeds() {
    let server = TestServer::start(vec![
        Canned::status(500, "Internal Server Error"),
        Canned::ok("recovered"),
    ]);
    let t = transport();
    let resp = t.get(&server.url("/flaky")).unwrap();
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"recovered");
    // Two requests hit the server.
    server.next_request();
    server.next_request();
}

#[test]
fn retries_on_429_honoring_retry_after() {
    let server = TestServer::start(vec![
        Canned::status(429, "Too Many Requests").header("retry-after", "0"),
        Canned::ok("ok"),
    ]);
    let t = transport();
    let resp = t.get(&server.url("/limited")).unwrap();
    assert_eq!(resp.status, 200);
    server.next_request();
    server.next_request();
}

#[test]
fn gives_up_after_max_retries() {
    let server = TestServer::start(vec![Canned::status(503, "Unavailable")]);
    let t = transport(); // max_retries = 2 → 3 total attempts
    let err = t.get(&server.url("/down")).unwrap_err();
    assert_eq!(err.code, ErrorCode::OperationError);
    assert!(err.message.contains("3 attempts"), "{}", err.message);
    for _ in 0..3 {
        server.next_request();
    }
}

#[test]
fn does_not_retry_client_errors() {
    let server = TestServer::start(vec![Canned::status(404, "Not Found")]);
    let t = transport();
    let resp = t.get(&server.url("/missing")).unwrap();
    assert_eq!(resp.status, 404);
    server.next_request();
    // Only one request: 404 is not retryable.
    assert!(server.requests.try_recv().is_err());
}

#[test]
fn timeout_is_retried_then_fails() {
    let server = TestServer::start(vec![Canned::ok("slow").delay(Duration::from_secs(30))]);
    let t = Transport::new(TransportConfig {
        timeout: Duration::from_millis(100),
        max_retries: 1,
        backoff_base: Duration::from_millis(1),
        backoff_max: Duration::from_millis(5),
        ..Default::default()
    })
    .unwrap();
    let err = t.get(&server.url("/slow")).unwrap_err();
    assert_eq!(err.code, ErrorCode::OperationError);
    // Two attempts (initial + 1 retry).
    server.next_request();
    server.next_request();
}

#[test]
fn bearer_auth_header_is_sent() {
    let server = TestServer::start(vec![Canned::ok("secret")]);
    let t = transport();
    let resp = t
        .get_authorized(
            &server.url("/private"),
            &Auth::Bearer("tok-123".to_string()),
        )
        .unwrap();
    assert_eq!(resp.body, b"secret");
    let (_line, headers) = server.next_request();
    assert!(
        headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case("authorization: Bearer tok-123")),
        "headers: {headers:?}"
    );
}

#[test]
fn token_never_appears_in_errors() {
    // Point at a port that refuses connections; the bearer token must not
    // leak into the error message.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener); // nothing listening → connect error
    let t = Transport::new(TransportConfig {
        max_retries: 0,
        timeout: Duration::from_secs(2),
        ..Default::default()
    })
    .unwrap();
    let err = t
        .get_authorized(
            &format!("http://127.0.0.1:{port}/x"),
            &Auth::Bearer("leak-check-token-xyz".to_string()),
        )
        .unwrap_err();
    assert!(
        !err.message.contains("leak-check-token-xyz"),
        "{}",
        err.message
    );
}

#[test]
fn userinfo_in_url_is_sanitized_from_errors() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let t = Transport::new(TransportConfig {
        max_retries: 0,
        timeout: Duration::from_secs(2),
        ..Default::default()
    })
    .unwrap();
    // Note: userinfo in the URL is unusual; reqwest may reject it outright.
    // Either way the password must not appear in the error.
    let err = t
        .get(&format!("http://user:p4ssw0rd@127.0.0.1:{port}/x"))
        .unwrap_err();
    assert!(!err.message.contains("p4ssw0rd"), "{}", err.message);
}

#[test]
fn explicit_proxy_receives_absolute_uri() {
    // A tiny "proxy": accepts one connection, records the request line,
    // replies 200. reqwest sends the absolute URI for http:// via proxies.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy_addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let _ = tx.send(line.trim().to_string());
            // Drain headers.
            loop {
                let mut l = String::new();
                match reader.read_line(&mut l) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if l.trim().is_empty() => break,
                    _ => {}
                }
            }
            let body = b"via-proxy";
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                )
                .as_bytes(),
            );
            let _ = stream.write_all(body);
        }
    });

    let t = Transport::new(TransportConfig {
        proxy_url: Some(format!("http://{proxy_addr}")),
        timeout: Duration::from_secs(5),
        max_retries: 0,
        ..Default::default()
    })
    .unwrap();
    // Target server need not exist — proxy intercepts the request.
    let resp = t.get("http://example.invalid/pkg").unwrap();
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"via-proxy");
    let request_line = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        request_line.starts_with("GET http://example.invalid/pkg"),
        "expected absolute-URI via proxy, got: {request_line}"
    );
}

#[test]
fn offline_mode_fails_fast_without_network() {
    let t = Transport::new(TransportConfig {
        offline: true,
        ..Default::default()
    })
    .unwrap();
    let err = t.get("http://127.0.0.1:1/").unwrap_err();
    assert_eq!(err.code, ErrorCode::OperationError);
    assert!(err.message.contains("offline"));
}

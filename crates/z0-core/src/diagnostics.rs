//! Structured diagnostics and tracing events.
//!
//! All user-facing diagnostics should be represented as [`Diagnostic`] values
//! and rendered through [`render_diagnostic_human`] or
//! [`render_diagnostic_json`] so human and machine-readable output stay
//! consistent. [`TraceEvent`] provides the same treatment for internal
//! tracing. All rendered strings pass through [`crate::redact::redact_secrets`].

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::{AppError, ErrorCode};
use crate::redact::redact_secrets;

/// Severity/level shared by diagnostics and trace events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Operation failed; exit nonzero.
    Error,
    /// Suspicious or deprecated usage; operation may continue.
    Warning,
    /// Informational message.
    Info,
    /// Debugging detail, typically behind a verbosity flag.
    Debug,
    /// Fine-grained tracing detail.
    Trace,
}

impl Level {
    /// Stable lowercase label used in rendered output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// Source location attached to a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    /// Path of the file the diagnostic refers to.
    pub path: String,
    /// 1-based line number.
    pub line: u32,
    /// 1-based column number.
    pub column: u32,
}

/// A structured, user-facing diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How severe the diagnostic is.
    pub severity: Level,
    /// Optional stable error classification.
    pub code: Option<ErrorCode>,
    /// Human-readable description of the problem.
    pub message: String,
    /// Optional remediation hint.
    pub hint: Option<String>,
    /// Optional source location.
    pub span: Option<Span>,
}

impl Diagnostic {
    /// Creates a diagnostic with the given severity and message.
    pub fn new(severity: Level, message: impl Into<String>) -> Self {
        Self {
            severity,
            code: None,
            message: message.into(),
            hint: None,
            span: None,
        }
    }

    /// Attaches a stable error code.
    pub fn with_code(mut self, code: ErrorCode) -> Self {
        self.code = Some(code);
        self
    }

    /// Attaches a remediation hint.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Attaches a source span.
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Converts a terminal [`AppError`] into an error diagnostic.
    pub fn from_error(error: &AppError) -> Self {
        Self::new(Level::Error, error.message.clone())
            .with_code(error.code)
            .with_optional_hint(error.hint.clone())
    }

    fn with_optional_hint(mut self, hint: Option<String>) -> Self {
        self.hint = hint;
        self
    }
}

/// A structured tracing event for internal observability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEvent {
    /// Event level.
    pub level: Level,
    /// Subsystem or module that emitted the event (e.g. `z0::cache`).
    pub target: String,
    /// Short event description.
    pub message: String,
    /// Structured key/value fields; sorted for deterministic output.
    pub fields: BTreeMap<String, String>,
}

impl TraceEvent {
    /// Creates an event with the given level, target, and message.
    pub fn new(level: Level, target: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            level,
            target: target.into(),
            message: message.into(),
            fields: BTreeMap::new(),
        }
    }

    /// Adds a structured field.
    pub fn with_field(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }
}

/// Renders a diagnostic for humans (stderr).
///
/// Shape:
/// ```text
/// error[USAGE_ERROR]: message
///   --> path:line:col
///   = hint: remediation
/// ```
pub fn render_diagnostic_human(diagnostic: &Diagnostic) -> String {
    let mut out = String::new();
    let severity = diagnostic.severity.as_str();
    let message = redact_secrets(&diagnostic.message);
    match diagnostic.code {
        Some(code) => out.push_str(&format!("{severity}[{}]: {message}\n", code.as_str())),
        None => out.push_str(&format!("{severity}: {message}\n")),
    }
    if let Some(span) = &diagnostic.span {
        out.push_str(&format!(
            "  --> {}:{}:{}\n",
            redact_secrets(&span.path),
            span.line,
            span.column
        ));
    }
    if let Some(hint) = &diagnostic.hint {
        out.push_str(&format!("  = hint: {}\n", redact_secrets(hint)));
    }
    out
}

/// Renders a diagnostic as a single-line JSON object (stderr in `--json` mode).
pub fn render_diagnostic_json(diagnostic: &Diagnostic) -> String {
    #[derive(Serialize)]
    struct JsonSpan {
        path: String,
        line: u32,
        column: u32,
    }
    #[derive(Serialize)]
    struct JsonDiagnostic<'a> {
        severity: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<&'a str>,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        hint: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        span: Option<JsonSpan>,
    }
    let rendered = JsonDiagnostic {
        severity: diagnostic.severity.as_str(),
        code: diagnostic.code.map(ErrorCode::as_str),
        message: redact_secrets(&diagnostic.message),
        hint: diagnostic.hint.as_deref().map(redact_secrets),
        span: diagnostic.span.as_ref().map(|s| JsonSpan {
            path: redact_secrets(&s.path),
            line: s.line,
            column: s.column,
        }),
    };
    // Serialization of this plain struct cannot fail; fall back to a minimal
    // object rather than panicking if it ever does.
    serde_json::to_string(&rendered).unwrap_or_else(|_| {
        "{\"severity\":\"error\",\"message\":\"failed to render diagnostic\"}".to_owned()
    })
}

/// Renders a trace event for humans.
pub fn render_event_human(event: &TraceEvent) -> String {
    let mut out = format!(
        "{}[{}]: {}",
        event.level.as_str(),
        redact_secrets(&event.target),
        redact_secrets(&event.message)
    );
    for (key, value) in &event.fields {
        out.push_str(&format!(" {}={}", key, redact_secrets(value)));
    }
    out.push('\n');
    out
}

/// Renders a trace event as a single-line JSON object.
pub fn render_event_json(event: &TraceEvent) -> String {
    #[derive(Serialize)]
    struct JsonEvent<'a> {
        level: &'a str,
        target: String,
        message: String,
        fields: BTreeMap<String, String>,
    }
    let rendered = JsonEvent {
        level: event.level.as_str(),
        target: redact_secrets(&event.target),
        message: redact_secrets(&event.message),
        fields: event
            .fields
            .iter()
            .map(|(k, v)| (k.clone(), redact_secrets(v)))
            .collect(),
    };
    serde_json::to_string(&rendered).unwrap_or_else(|_| {
        "{\"level\":\"error\",\"message\":\"failed to render event\"}".to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Diagnostic, Level, Span, TraceEvent, render_diagnostic_human, render_diagnostic_json,
        render_event_human, render_event_json,
    };
    use crate::error::{AppError, ErrorCode};
    use serde_json::Value;

    #[test]
    fn human_diagnostic_with_code_hint_and_span() {
        let d = Diagnostic::new(Level::Error, "unknown command 'x'")
            .with_code(ErrorCode::UsageError)
            .with_hint("Run `z0 --help`")
            .with_span(Span {
                path: "main.rs".into(),
                line: 3,
                column: 7,
            });
        let out = render_diagnostic_human(&d);
        assert!(out.contains("error[USAGE_ERROR]: unknown command 'x'"));
        assert!(out.contains("--> main.rs:3:7"));
        assert!(out.contains("= hint: Run `z0 --help`"));
    }

    #[test]
    fn human_diagnostic_minimal() {
        let d = Diagnostic::new(Level::Warning, "deprecated flag");
        let out = render_diagnostic_human(&d);
        assert_eq!(out, "warning: deprecated flag\n");
    }

    #[test]
    fn json_diagnostic_shape() {
        let d = Diagnostic::new(Level::Error, "boom")
            .with_code(ErrorCode::InternalError)
            .with_hint("retry");
        let json = render_diagnostic_json(&d);
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["severity"], "error");
        assert_eq!(v["code"], "INTERNAL_ERROR");
        assert_eq!(v["message"], "boom");
        assert_eq!(v["hint"], "retry");
        assert!(v.get("span").is_none());
    }

    #[test]
    fn diagnostics_redact_secrets_in_both_formats() {
        let d = Diagnostic::new(Level::Error, "failed: token=abc123 password: hunter2")
            .with_hint("see Bearer sekrit-token");
        let human = render_diagnostic_human(&d);
        let json = render_diagnostic_json(&d);
        for rendered in [human, json] {
            assert!(!rendered.contains("abc123"));
            assert!(!rendered.contains("hunter2"));
            assert!(!rendered.contains("sekrit-token"));
        }
    }

    #[test]
    fn from_error_maps_app_error() {
        let err = AppError::usage("bad input").with_hint("fix it");
        let d = Diagnostic::from_error(&err);
        assert_eq!(d.severity, Level::Error);
        assert_eq!(d.code, Some(ErrorCode::UsageError));
        assert_eq!(d.hint.as_deref(), Some("fix it"));
    }

    #[test]
    fn human_event_renders_fields_sorted() {
        let e = TraceEvent::new(Level::Info, "z0::cache", "hit")
            .with_field("key", "abc")
            .with_field("age", "3");
        let out = render_event_human(&e);
        assert_eq!(out, "info[z0::cache]: hit age=3 key=abc\n");
    }

    #[test]
    fn json_event_shape_and_redaction() {
        let e = TraceEvent::new(Level::Debug, "z0::net", "request")
            .with_field("url", "https://x/?token=sekrit");
        let v: Value = serde_json::from_str(&render_event_json(&e)).unwrap();
        assert_eq!(v["level"], "debug");
        assert_eq!(v["target"], "z0::net");
        assert_eq!(v["fields"]["url"], "https://x/?token=***");
        assert!(!render_event_json(&e).contains("sekrit"));
    }
}

//! Versioned machine-readable output envelope.
//!
//! JSON mode emits a single JSON document on stdout; all human diagnostics go
//! to stderr. See `docs/CLI.md` for the schema contract.

use serde::Serialize;

use crate::error::AppError;
use crate::redact::redact_secrets;

/// Version of the machine-readable output schema.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct SuccessEnvelope<'a, T: Serialize> {
    schema_version: u32,
    ok: bool,
    data: &'a T,
}

#[derive(Serialize)]
struct FailureEnvelope {
    schema_version: u32,
    ok: bool,
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: crate::error::ErrorCode,
    exit_code: u8,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
}

/// Serializes a successful result as a versioned JSON envelope.
pub fn success_json<T: Serialize>(data: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(&SuccessEnvelope {
        schema_version: SCHEMA_VERSION,
        ok: true,
        data,
    })
}

/// Serializes a failure as a versioned JSON envelope.
///
/// Messages and hints pass through [`redact_secrets`] so credentials cannot
/// leak into machine-readable output.
pub fn failure_json(error: &AppError) -> Result<String, serde_json::Error> {
    serde_json::to_string(&FailureEnvelope {
        schema_version: SCHEMA_VERSION,
        ok: false,
        error: ErrorBody {
            code: error.code,
            exit_code: error.exit_code(),
            message: redact_secrets(&error.message),
            hint: error.hint.as_deref().map(redact_secrets),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{SCHEMA_VERSION, failure_json, success_json};
    use crate::error::{AppError, ErrorCode};
    use serde_json::Value;

    #[test]
    fn success_envelope_shape() {
        let json = success_json(&serde_json::json!({"version": "0.1.0"})).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["schema_version"], SCHEMA_VERSION);
        assert_eq!(v["ok"], true);
        assert_eq!(v["data"]["version"], "0.1.0");
    }

    #[test]
    fn failure_envelope_shape() {
        let err = AppError::usage("unknown command 'x'").with_hint("Run z0 --help");
        let json = failure_json(&err).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["schema_version"], SCHEMA_VERSION);
        assert_eq!(v["ok"], false);
        assert_eq!(v["error"]["code"], "USAGE_ERROR");
        assert_eq!(v["error"]["exit_code"], 2);
        assert_eq!(v["error"]["message"], "unknown command 'x'");
        assert_eq!(v["error"]["hint"], "Run z0 --help");
    }

    #[test]
    fn failure_envelope_redacts_secrets() {
        let err = AppError::new(
            ErrorCode::OperationError,
            "request failed with token=abc123 and password: hunter2",
        );
        let json = failure_json(&err).unwrap();
        assert!(!json.contains("abc123"));
        assert!(!json.contains("hunter2"));
        assert!(json.contains("***"));
    }

    #[test]
    fn failure_envelope_omits_absent_hint() {
        let err = AppError::new(ErrorCode::InternalError, "boom");
        let json = failure_json(&err).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert!(v["error"].get("hint").is_none());
    }
}

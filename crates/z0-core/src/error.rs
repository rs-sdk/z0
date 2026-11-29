//! Stable machine-readable error codes and process exit-code mapping.
//!
//! Every user-facing failure in z0 should be representable as an [`AppError`]
//! so CLI output, logs, and machine-readable envelopes share one contract.
//! See `docs/CLI.md` for the documented exit-code table.

use std::fmt;

/// Stable, machine-readable error classification.
///
/// Codes are part of the public CLI contract. New codes may be added, but
/// existing codes must never be renamed or repurposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// Command-line usage error: unknown command, unknown option, bad argument.
    UsageError,
    /// Configuration file is missing, malformed, or violates the schema.
    ConfigError,
    /// Input data failed validation (manifest, lockfile, fixture, archive).
    ValidationError,
    /// The operation was denied by permissions or policy.
    PermissionError,
    /// The operation could not be completed (I/O, network, runtime failure).
    OperationError,
    /// Unexpected internal failure; should be rare and always reported.
    InternalError,
}

impl ErrorCode {
    /// Returns the stable string form used in JSON output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UsageError => "USAGE_ERROR",
            Self::ConfigError => "CONFIG_ERROR",
            Self::ValidationError => "VALIDATION_ERROR",
            Self::PermissionError => "PERMISSION_ERROR",
            Self::OperationError => "OPERATION_ERROR",
            Self::InternalError => "INTERNAL_ERROR",
        }
    }

    /// Maps the error class to the documented process exit code.
    ///
    /// The mapping is intentionally small and stable; finer distinctions
    /// belong in [`ErrorCode`], not in new exit codes.
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::UsageError => 2,
            Self::ConfigError => 3,
            Self::ValidationError => 4,
            Self::PermissionError => 5,
            Self::OperationError => 6,
            Self::InternalError => 70,
        }
    }
}

/// A user-facing failure with a stable code, message, and optional hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    /// Stable machine-readable classification.
    pub code: ErrorCode,
    /// Human-readable, actionable description. May be redacted before display.
    pub message: String,
    /// Optional remediation hint shown to the user.
    pub hint: Option<String>,
}

impl AppError {
    /// Creates an error with the given code and message.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            hint: None,
        }
    }

    /// Creates a [`ErrorCode::UsageError`] for command-line misuse.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UsageError, message)
    }

    /// Attaches a remediation hint.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Process exit code for this error.
    pub fn exit_code(&self) -> u8 {
        self.code.exit_code()
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::{AppError, ErrorCode};

    #[test]
    fn error_codes_have_stable_strings() {
        assert_eq!(ErrorCode::UsageError.as_str(), "USAGE_ERROR");
        assert_eq!(ErrorCode::InternalError.as_str(), "INTERNAL_ERROR");
    }

    #[test]
    fn exit_codes_are_stable_and_distinct() {
        assert_eq!(ErrorCode::UsageError.exit_code(), 2);
        assert_eq!(ErrorCode::ConfigError.exit_code(), 3);
        assert_eq!(ErrorCode::ValidationError.exit_code(), 4);
        assert_eq!(ErrorCode::PermissionError.exit_code(), 5);
        assert_eq!(ErrorCode::OperationError.exit_code(), 6);
        assert_eq!(ErrorCode::InternalError.exit_code(), 70);
    }

    #[test]
    fn app_error_carries_hint() {
        let err = AppError::usage("unknown command 'x'").with_hint("Run z0 --help");
        assert_eq!(err.code, ErrorCode::UsageError);
        assert_eq!(err.hint.as_deref(), Some("Run z0 --help"));
        assert_eq!(err.exit_code(), 2);
    }
}

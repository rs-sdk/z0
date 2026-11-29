//! Shared domain types for the z0 toolchain.
//!
//! Keep this crate independent from CLI presentation and language-engine internals.

pub mod diagnostics;
pub mod error;
pub mod output;
pub mod redact;

/// Product version compiled into the workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Language families recognized by the project model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    JavaScript,
    TypeScript,
    Jsx,
    Python,
}

impl Language {
    /// Returns the conventional file extensions associated with this language.
    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::JavaScript => &["js", "mjs", "cjs"],
            Self::TypeScript => &["ts", "mts", "cts"],
            Self::Jsx => &["jsx", "tsx"],
            Self::Python => &["py", "pyi"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn language_extensions_are_explicit() {
        assert_eq!(Language::JavaScript.extensions(), &["js", "mjs", "cjs"]);
        assert_eq!(Language::Python.extensions(), &["py", "pyi"]);
    }
}

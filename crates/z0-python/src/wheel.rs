//! Wheel filename parsing and tag compatibility (PEP 427 / PEP 425).
//!
//! A wheel filename is
//! `{distribution}[-{version}][-{build}]?-{pytag}-{abitag}-{plattag}.whl`
//! where each tag position is a compressed tag set: `.`-separated
//! alternatives that form a cartesian product. A wheel is compatible
//! with an interpreter when *some* combination of its tags matches —
//! equivalently, each position must intersect the interpreter's tag
//! set independently.
//!
//! This module validates filenames and answers compatibility questions;
//! generating a real interpreter's tag list (abi3 fallbacks, `py30`-style
//! tags, platform tag lists) is runtime/platform work done elsewhere.

use pep440_rs::Version;
use std::str::FromStr;
use z0_core::error::{AppError, ErrorCode};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
}

/// A parsed `.whl` filename.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WheelFile {
    /// Distribution name component (escaped: `-` → `_`).
    pub distribution: String,
    /// PEP 440 version component.
    pub version: String,
    /// Optional build tag (`N...` prefix required by spec).
    pub build: Option<String>,
    /// Python implementation tags (`py3`, `cp312`, `py2.py3`, …).
    pub python_tags: Vec<String>,
    /// ABI tags (`none`, `cp312`, `abi3`, …).
    pub abi_tags: Vec<String>,
    /// Platform tags (`any`, `manylinux_2_17_x86_64`, …).
    pub platform_tags: Vec<String>,
}

/// Parses and validates a wheel filename. Rejects malformed names,
/// non-PEP440 versions, bad build tags, and empty tag components.
pub fn parse_wheel_filename(name: &str) -> Result<WheelFile, AppError> {
    let stem = name
        .strip_suffix(".whl")
        .ok_or_else(|| invalid(format!("'{name}' is not a .whl filename")))?;
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() != 5 && parts.len() != 6 {
        return Err(invalid(format!(
            "wheel filename '{name}' must have 5 or 6 '-'-separated components"
        )));
    }
    let (dist, ver, build, py, abi, plat) = if parts.len() == 5 {
        (parts[0], parts[1], None, parts[2], parts[3], parts[4])
    } else {
        (
            parts[0],
            parts[1],
            Some(parts[2]),
            parts[3],
            parts[4],
            parts[5],
        )
    };
    if dist.is_empty() {
        return Err(invalid(format!("wheel '{name}' has empty distribution")));
    }
    Version::from_str(ver)
        .map_err(|e| invalid(format!("wheel '{name}' has invalid version '{ver}': {e}")))?;
    if let Some(b) = build {
        let ok = b.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && b.chars().next().is_some_and(|c| c.is_ascii_digit());
        if !ok {
            return Err(invalid(format!(
                "wheel '{name}' has invalid build tag '{b}'"
            )));
        }
    }
    Ok(WheelFile {
        distribution: dist.to_string(),
        version: ver.to_string(),
        build: build.map(str::to_string),
        python_tags: parse_tag_set(py, name)?,
        abi_tags: parse_tag_set(abi, name)?,
        platform_tags: parse_tag_set(plat, name)?,
    })
}

fn parse_tag_set(field: &str, name: &str) -> Result<Vec<String>, AppError> {
    let tags: Vec<String> = field.split('.').map(str::to_string).collect();
    if tags.iter().any(|t| t.is_empty()) {
        return Err(invalid(format!(
            "wheel '{name}' has an empty tag in '{field}'"
        )));
    }
    Ok(tags)
}

/// The tag sets an interpreter supports, one list per wheel position.
/// Each list holds individual tags (not `.`-compressed).
#[derive(Debug, Clone, Default)]
pub struct InterpreterTags {
    /// e.g. `["cp312", "cp311", …, "py3", "py2.py3"→ split]`.
    pub python_tags: Vec<String>,
    /// e.g. `["cp312", "abi3", "none"]`.
    pub abi_tags: Vec<String>,
    /// e.g. `["any"]` or platform-specific tags.
    pub platform_tags: Vec<String>,
}

impl InterpreterTags {
    /// Tags of a pure-Python interpreter: `py3`-family python tags, `none`
    /// ABI, `any` platform — the common denominator for `py3-none-any`
    /// wheels.
    pub fn pure_python() -> Self {
        Self {
            python_tags: vec!["py3".into(), "py30".into(), "py31".into()],
            abi_tags: vec!["none".into()],
            platform_tags: vec!["any".into()],
        }
    }

    /// Whether `wheel` is installable on this interpreter: every tag
    /// position must intersect (cartesian-product semantics of the
    /// compressed tag set).
    pub fn accepts(&self, wheel: &WheelFile) -> bool {
        self.python_compatible(wheel)
            && intersects(&wheel.abi_tags, &self.abi_tags)
            && intersects(&wheel.platform_tags, &self.platform_tags)
    }

    /// Python-tag compatibility, including the abi3 forward-compat rule:
    /// a `cp3N-abi3` wheel runs on any `cp3M` interpreter with `M >= N`
    /// (that's the entire point of the stable ABI).
    fn python_compatible(&self, wheel: &WheelFile) -> bool {
        if intersects(&wheel.python_tags, &self.python_tags) {
            return true;
        }
        if !wheel.abi_tags.iter().any(|t| t == "abi3") {
            return false;
        }
        wheel.python_tags.iter().any(|wt| {
            cp3_minor(wt).is_some_and(|wn| {
                self.python_tags
                    .iter()
                    .filter_map(|it| cp3_minor(it))
                    .any(|im| im >= wn)
            })
        })
    }
}

/// `cp39`/`cp312` → `Some(9)`/`Some(12)`; other tags → `None`.
fn cp3_minor(tag: &str) -> Option<u64> {
    let rest = tag.strip_prefix("cp3")?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn intersects(wheel: &[String], interp: &[String]) -> bool {
    wheel.iter().any(|t| interp.contains(t))
}

//! Python packaging metadata: PEP 440 versions, PEP 508 requirements
//! and environment markers, wheel filename/tag compatibility, and the
//! PyPI JSON-API model.
//!
//! Built on the mature `pep440_rs`/`pep508_rs` crates (PyO3 ecosystem)
//! rather than hand-rolled parsers — PEP 440/508 edge cases are subtle
//! and already battle-tested there.
//!
//! - [`wheel`]: `.whl` filename parsing + compressed-tag-set
//!   compatibility against interpreter tag lists.
//! - [`pypi`]: JSON-API response model, `requires_python`/`requires_dist`
//!   evaluation, max-satisfying version selection.

pub mod pypi;
pub mod wheel;

pub use pep440_rs::{Version, VersionSpecifier, VersionSpecifiers};
pub use pep508_rs::{ExtraName, MarkerEnvironment, MarkerEnvironmentBuilder, Requirement};
pub use pypi::{
    File as DistFile, Info, PypiResponse, applicable_requires_dist, max_satisfying,
    parse_requirement, parse_specifiers, version_satisfies,
};
pub use wheel::{InterpreterTags, WheelFile, parse_wheel_filename};

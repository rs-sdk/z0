//! npm registry metadata and semver resolution (prototype, Z0-014).
//!
//! - [`packument`]: serde model for registry metadata documents.
//! - [`range`]: npm semver range grammar (`||`, hyphen, x-ranges, `~`,
//!   `^`, partials, prerelease gating).
//! - [`resolve`]: dependency-spec parsing and max-satisfying resolution
//!   against a [`packument::Packument`].
//!
//! Transport (`z0-net`), blob storage (`z0-cache`), and extraction
//! (`z0-archive`) are deliberately not wired here — this crate is pure
//! metadata/semantics so it stays unit-testable offline.

pub mod packument;
pub mod range;
pub mod resolve;

pub use packument::{Dist, Packument, VersionMeta};
pub use range::Range;
pub use resolve::{DepSpec, Resolved, resolve, resolve_direct, resolve_str};

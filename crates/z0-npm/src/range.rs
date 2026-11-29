//! npm semver range parsing and matching.
//!
//! Implements the node-semver range grammar used by npm `package.json`
//! dependency specs:
//!
//! - `||` unions of comparator sets (space = AND within a set)
//! - comparators `< <= > >= =` and bare versions
//! - partial versions: `1`, `1.2` (x-ranges: `1.x`, `1.2.*`)
//! - tilde `~` and caret `^` ranges
//! - hyphen ranges `1.2.3 - 2.3.4` (with partial-bound semantics)
//! - prerelease gating: a prerelease version only satisfies a comparator
//!   set if some comparator shares its `[major, minor, patch]` tuple and
//!   itself carries a prerelease (npm/node-semver rule)
//!
//! Build metadata (`+build`) is ignored, matching npm. Versions are
//! ordered by [`semver::Version`].

use semver::{Prerelease, Version};
use z0_core::error::{AppError, ErrorCode};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cmp {
    Lt,
    Lte,
    Gt,
    Gte,
    Eq,
}

/// One primitive bound inside a comparator set.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prim {
    cmp: Cmp,
    ver: Version,
    /// `[major, minor, patch]` of the comparator *when it carried a
    /// prerelease* — used for npm's prerelease-matching rule.
    pre_tuple: Option<(u64, u64, u64)>,
}

/// A parsed npm range: OR of AND-ed comparator sets. An empty `sets`
/// vec would be meaningless; `*`/empty parses to a single empty set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    sets: Vec<Vec<Prim>>,
}

impl Range {
    /// Parses an npm semver range. Empty/`*`/`x` match any stable version.
    pub fn parse(spec: &str) -> Result<Self, AppError> {
        let spec = spec.trim();
        if spec.is_empty() || spec == "*" || spec.eq_ignore_ascii_case("x") {
            return Ok(Self {
                sets: vec![Vec::new()],
            });
        }
        let mut sets = Vec::new();
        for alt in spec.split("||") {
            let alt = alt.trim();
            if alt.is_empty() {
                continue;
            }
            sets.push(parse_set(alt)?);
        }
        if sets.is_empty() {
            return Err(invalid(format!("empty semver range '{spec}'")));
        }
        Ok(Self { sets })
    }

    /// Whether `v` satisfies the range (including the prerelease rule).
    pub fn matches(&self, v: &Version) -> bool {
        self.sets.iter().any(|set| set_matches(set, v))
    }

    /// Whether any comparator in the range carries a prerelease — used
    /// by resolvers to decide whether prerelease versions are eligible.
    pub fn mentions_prerelease(&self) -> bool {
        self.sets.iter().flatten().any(|p| p.pre_tuple.is_some())
    }
}

fn set_matches(set: &[Prim], v: &Version) -> bool {
    if !set.iter().all(|p| prim_matches(p, v)) {
        return false;
    }
    if v.pre.is_empty() {
        return true;
    }
    // npm rule: a prerelease only matches if a comparator shares its
    // [major, minor, patch] tuple and itself has a prerelease.
    let tuple = (v.major, v.minor, v.patch);
    set.iter().any(|p| p.pre_tuple == Some(tuple))
}

fn prim_matches(p: &Prim, v: &Version) -> bool {
    match p.cmp {
        Cmp::Lt => v < &p.ver,
        Cmp::Lte => v <= &p.ver,
        Cmp::Gt => v > &p.ver,
        Cmp::Gte => v >= &p.ver,
        // npm ignores build metadata entirely; `semver::Version`'s `Eq`
        // does not, so compare precedence fields explicitly.
        Cmp::Eq => {
            v.major == p.ver.major
                && v.minor == p.ver.minor
                && v.patch == p.ver.patch
                && v.pre == p.ver.pre
        }
    }
}

// ---------- comparator-set parsing ----------

fn parse_set(alt: &str) -> Result<Vec<Prim>, AppError> {
    // Hyphen range: "A - B" (spaces required; "1.2.3-2.0.0" is a
    // prerelease, not a range).
    if let Some((lo, hi)) = alt.split_once(" - ") {
        if hi.contains(" - ") {
            return Err(invalid(format!("multiple hyphen ranges in '{alt}'")));
        }
        return parse_hyphen(lo.trim(), hi.trim());
    }

    // Tokenize on whitespace, re-joining an operator-only token with the
    // version that follows it (">= 1.2.3").
    let raw: Vec<&str> = alt.split_whitespace().collect();
    let mut tokens: Vec<String> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let t = raw[i];
        if matches!(t, "<" | "<=" | ">" | ">=" | "=" | "~" | "^") && i + 1 < raw.len() {
            tokens.push(format!("{t}{}", raw[i + 1]));
            i += 2;
        } else {
            tokens.push(t.to_string());
            i += 1;
        }
    }

    let mut prims = Vec::new();
    for tok in &tokens {
        prims.extend(expand_comparator(tok)?);
    }
    Ok(prims)
}

fn parse_hyphen(lo: &str, hi: &str) -> Result<Vec<Prim>, AppError> {
    let lo = parse_partial(lo)?;
    let hi = parse_partial(hi)?;
    let mut prims = Vec::new();
    // Lower bound: partial → >= filled with zeros.
    if !lo.all_x() {
        prims.push(Prim {
            cmp: Cmp::Gte,
            ver: lo.fill_version(),
            pre_tuple: lo.pre_tuple(),
        });
    }
    // Upper bound: full version → <=; partial → < next increment.
    if hi.all_x() {
        // "- x" upper bound is unbounded.
    } else if hi.is_full() {
        prims.push(Prim {
            cmp: Cmp::Lte,
            ver: hi.fill_version(),
            pre_tuple: hi.pre_tuple(),
        });
    } else {
        prims.push(Prim {
            cmp: Cmp::Lt,
            ver: hi.increment_upper()?,
            pre_tuple: None,
        });
    }
    Ok(prims)
}

// ---------- partial versions ----------

/// A possibly-partial version: up to three numeric-or-wildcard parts
/// plus an optional prerelease.
#[derive(Debug, Clone)]
struct Partial {
    /// major, minor, patch — `None` for `x`/`*`/omitted.
    nums: [Option<u64>; 3],
    pre: Option<Prerelease>,
}

impl Partial {
    fn all_x(&self) -> bool {
        self.nums.iter().all(|n| n.is_none())
    }

    /// All three positions numeric → a complete `x.y.z[-pre]`.
    fn is_full(&self) -> bool {
        self.nums.iter().all(|n| n.is_some())
    }

    /// Version with wildcards/omissions filled by zero.
    fn fill_version(&self) -> Version {
        let mut v = Version::new(
            self.nums[0].unwrap_or(0),
            self.nums[1].unwrap_or(0),
            self.nums[2].unwrap_or(0),
        );
        if let Some(pre) = &self.pre {
            v.pre = pre.clone();
        }
        v
    }

    /// `(major, minor, patch)` when this partial carried a prerelease.
    fn pre_tuple(&self) -> Option<(u64, u64, u64)> {
        self.pre.as_ref().map(|_| {
            (
                self.nums[0].unwrap_or(0),
                self.nums[1].unwrap_or(0),
                self.nums[2].unwrap_or(0),
            )
        })
    }

    /// Index of the first wildcard/omitted position, or `None` if full.
    fn first_x(&self) -> Option<usize> {
        self.nums.iter().position(|n| n.is_none())
    }

    /// Upper bound for a partial range: increment the component before
    /// the first wildcard (`1.2` → `1.3.0`, `1` → `2.0.0`).
    fn increment_upper(&self) -> Result<Version, AppError> {
        let i = self
            .first_x()
            .ok_or_else(|| invalid("increment_upper on full version"))?;
        let mut n = [
            self.nums[0].unwrap_or(0),
            self.nums[1].unwrap_or(0),
            self.nums[2].unwrap_or(0),
        ];
        if i == 0 {
            // All wildcards — unbounded; callers must check all_x first.
            return Err(invalid("cannot increment an all-wildcard partial"));
        }
        n[i - 1] += 1;
        for x in n.iter_mut().skip(i) {
            *x = 0;
        }
        Ok(Version::new(n[0], n[1], n[2]))
    }
}

/// Parses `1`, `1.2`, `1.2.3`, `1.x`, `1.2.*`, `v1.2.3`, with optional
/// `-prerelease`. Build metadata is discarded.
fn parse_partial(s: &str) -> Result<Partial, AppError> {
    let s = s.trim().trim_start_matches('v').trim_start_matches('=');
    if s.is_empty() {
        return Err(invalid("empty version in range"));
    }
    // Strip build metadata.
    let s = s.split('+').next().unwrap_or(s);
    // Split prerelease on the first '-' after the core.
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut nums: [Option<u64>; 3] = [None; 3];
    let mut count = 0;
    for part in core.split('.') {
        if count >= 3 {
            return Err(invalid(format!("too many version parts in '{s}'")));
        }
        let p = part.trim();
        nums[count] = if p.is_empty() || matches!(p, "x" | "X" | "*") {
            None
        } else {
            Some(
                p.parse::<u64>()
                    .map_err(|_| invalid(format!("invalid version part '{p}' in '{s}'")))?,
            )
        };
        count += 1;
    }
    if count == 0 {
        return Err(invalid(format!("empty version in '{s}'")));
    }
    let pre = match pre {
        Some(p) if !p.is_empty() => Some(
            Prerelease::new(p).map_err(|e| invalid(format!("invalid prerelease in '{s}': {e}")))?,
        ),
        _ => None,
    };
    Ok(Partial { nums, pre })
}

// ---------- comparator expansion ----------

fn v3(a: u64, b: u64, c: u64) -> Version {
    Version::new(a, b, c)
}

fn expand_comparator(tok: &str) -> Result<Vec<Prim>, AppError> {
    // Split operator prefix from version text.
    let (op, rest) = split_op(tok);
    let p = parse_partial(rest)?;

    // Bare "*"/"x" comparator inside a set is a no-op.
    if p.all_x() {
        return Ok(Vec::new());
    }

    let pt = p.pre_tuple();
    let full = p.is_full();

    Ok(match op {
        None | Some('=') => {
            if full {
                vec![prim(Cmp::Eq, p.fill_version(), pt)]
            } else {
                // Partial → >=low <high; prerelease is dropped from the
                // lower bound (npm treats partial+pre as the filled low).
                let mut low = p.fill_version();
                low.pre = Prerelease::EMPTY;
                vec![
                    prim(Cmp::Gte, low, None),
                    prim(Cmp::Lt, p.increment_upper()?, None),
                ]
            }
        }
        Some('<') => vec![prim(Cmp::Lt, p.fill_version(), pt)],
        Some('L') => {
            // <= : full → <=v ; partial → <increment
            if full {
                vec![prim(Cmp::Lte, p.fill_version(), pt)]
            } else {
                vec![prim(Cmp::Lt, p.increment_upper()?, None)]
            }
        }
        Some('>') => {
            if full {
                vec![prim(Cmp::Gt, p.fill_version(), pt)]
            } else {
                vec![prim(Cmp::Gte, p.increment_upper()?, None)]
            }
        }
        Some('G') => vec![prim(Cmp::Gte, p.fill_version(), pt)],
        Some('~') => tilde(&p),
        Some('^') => caret(&p),
        _ => return Err(invalid(format!("unsupported range operator in '{tok}'"))),
    })
}

/// Splits an operator prefix from the version text. Two-character
/// operators are checked before their one-character prefixes.
fn split_op(tok: &str) -> (Option<char>, &str) {
    let t = tok.trim_start();
    for (prefix, op) in [
        ("<=", 'L'),
        (">=", 'G'),
        ("<", '<'),
        (">", '>'),
        ("=", '='),
        ("~", '~'),
        ("^", '^'),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return (Some(op), rest);
        }
    }
    (None, t)
}

fn prim(cmp: Cmp, ver: Version, pre_tuple: Option<(u64, u64, u64)>) -> Prim {
    Prim {
        cmp,
        ver,
        pre_tuple,
    }
}

fn tilde(p: &Partial) -> Vec<Prim> {
    let lower = p.fill_version();
    let upper = if p.nums[1].is_some() {
        // ~1.2[.3] → <1.3.0 ; ~0.2 → <0.3.0
        v3(p.nums[0].unwrap_or(0), p.nums[1].unwrap_or(0) + 1, 0)
    } else {
        // ~1 → <2.0.0
        v3(p.nums[0].unwrap_or(0) + 1, 0, 0)
    };
    vec![
        prim(Cmp::Gte, lower, p.pre_tuple()),
        prim(Cmp::Lt, upper, None),
    ]
}

fn caret(p: &Partial) -> Vec<Prim> {
    let maj = p.nums[0].unwrap_or(0);
    let min = p.nums[1];
    let pat = p.nums[2];
    let lower = p.fill_version();
    let upper = if maj > 0 {
        v3(maj + 1, 0, 0)
    } else if let Some(m) = min {
        if m > 0 {
            v3(0, m + 1, 0)
        } else if let Some(pt) = pat {
            // ^0.0.3 → <0.0.4 ; ^0.0.0 → <0.0.1 (exactly 0.0.0)
            v3(0, 0, pt + 1)
        } else {
            // ^0.0 → <0.1.0
            v3(0, 1, 0)
        }
    } else {
        // ^0 / ^0.x → <1.0.0
        v3(1, 0, 0)
    };
    vec![
        prim(Cmp::Gte, lower, p.pre_tuple()),
        prim(Cmp::Lt, upper, None),
    ]
}

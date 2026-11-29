use semver::Version;
use z0_npm::Range;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

fn matches(range: &str, version: &str) -> bool {
    Range::parse(range).unwrap().matches(&v(version))
}

fn assert_range(range: &str, yes: &[&str], no: &[&str]) {
    for ver in yes {
        assert!(matches(range, ver), "{range} should match {ver}");
    }
    for ver in no {
        assert!(!matches(range, ver), "{range} should NOT match {ver}");
    }
}

// Cases drawn from the node-semver README range grammar.

#[test]
fn star_and_empty_match_stable_only() {
    assert_range("*", &["1.0.0", "0.0.1", "2.3.4"], &["1.0.0-alpha"]);
    assert_range("", &["1.0.0"], &["1.0.0-alpha"]);
    assert_range("x", &["1.0.0"], &["1.0.0-alpha"]);
    assert_range("1.x", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
    assert_range("1.2.x", &["1.2.0", "1.2.9"], &["1.3.0", "1.1.9"]);
    assert_range("1.2.*", &["1.2.0"], &["1.3.0"]);
}

#[test]
fn exact_and_partial() {
    assert_range("1.2.3", &["1.2.3"], &["1.2.4", "1.2.2", "1.3.0"]);
    assert_range("=1.2.3", &["1.2.3"], &["1.2.4"]);
    assert_range("v1.2.3", &["1.2.3"], &["1.2.4"]);
    assert_range("1.2", &["1.2.0", "1.2.9"], &["1.3.0", "1.1.9"]);
    assert_range("1", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
}

#[test]
fn comparators() {
    assert_range(">1.2.3", &["1.2.4", "2.0.0"], &["1.2.3", "1.2.2"]);
    assert_range(">=1.2.3", &["1.2.3", "1.2.4"], &["1.2.2"]);
    assert_range("<1.2.3", &["1.2.2", "0.0.1"], &["1.2.3", "1.2.4"]);
    assert_range("<=1.2.3", &["1.2.3", "1.2.2"], &["1.2.4"]);
    assert_range(
        ">=1.2.3 <2.0.0",
        &["1.5.0", "1.9.9"],
        &["1.2.2", "2.0.0", "2.0.1"],
    );
    assert_range("> 1.2.3", &["1.2.4"], &["1.2.3"]); // space after op
}

#[test]
fn partial_comparator_bounds() {
    // npm: <=1.2 → <1.3.0 ; >1.2 → >=1.3.0
    assert_range("<=1.2", &["1.2.9"], &["1.3.0"]);
    assert_range(">1.2", &["1.3.0", "2.0.0"], &["1.2.9", "1.2.0"]);
    assert_range(">=1.2", &["1.2.0", "1.2.5"], &["1.1.9"]);
    assert_range("<1.2", &["1.1.9", "1.0.0"], &["1.2.0"]);
}

#[test]
fn tilde_ranges() {
    assert_range("~1.2.3", &["1.2.3", "1.2.9"], &["1.3.0", "1.2.2"]);
    assert_range("~1.2", &["1.2.0", "1.2.9"], &["1.3.0"]);
    assert_range("~1", &["1.0.0", "1.9.9"], &["2.0.0"]);
    assert_range("~0.2.3", &["0.2.3", "0.2.9"], &["0.3.0"]);
    assert_range("~0", &["0.0.0", "0.9.9"], &["1.0.0"]);
}

#[test]
fn caret_ranges() {
    assert_range("^1.2.3", &["1.2.3", "1.9.9"], &["2.0.0", "1.2.2"]);
    assert_range("^0.2.3", &["0.2.3", "0.2.9"], &["0.3.0", "0.2.2"]);
    assert_range("^0.0.3", &["0.0.3"], &["0.0.4", "0.1.0"]);
    assert_range("^0.0", &["0.0.0", "0.0.9"], &["0.1.0"]);
    assert_range("^0", &["0.0.0", "0.9.9"], &["1.0.0"]);
    assert_range("^1.2", &["1.2.0", "1.9.9"], &["2.0.0"]);
    assert_range("^0.2", &["0.2.0", "0.2.9"], &["0.3.0"]);
    assert_range("^1.x", &["1.0.0", "1.9.9"], &["2.0.0", "0.9.9"]);
}

#[test]
fn hyphen_ranges() {
    assert_range(
        "1.2.3 - 2.3.4",
        &["1.2.3", "2.0.0", "2.3.4"],
        &["1.2.2", "2.3.5"],
    );
    // partial upper → <next
    assert_range("1.2 - 2.3", &["1.2.0", "2.3.9"], &["2.4.0", "1.1.9"]);
    assert_range("1.2.3 - 2", &["1.2.3", "2.9.9"], &["3.0.0", "1.2.2"]);
    assert_range("1 - 2", &["1.0.0", "2.9.9"], &["3.0.0", "0.9.9"]);
}

#[test]
fn unions() {
    assert_range(
        "<1.0.0 || >=2.0.0",
        &["0.9.9", "2.0.0", "3.1.0"],
        &["1.0.0", "1.5.0"],
    );
    assert_range("^1.0.0 || ^2.0.0", &["1.5.0", "2.3.0"], &["3.0.0"]);
}

#[test]
fn prerelease_gating() {
    // npm: prerelease only matches when a comparator shares the tuple
    // and carries a prerelease — 1.0.1-alpha has a different tuple.
    assert!(!matches(">=1.0.0-alpha", "1.0.1-alpha"));
    assert!(matches(">=1.0.0-alpha", "1.0.0-beta"));
    assert!(matches(">=1.0.0-alpha", "1.0.0"));
    // without prerelease comparator, prereleases never match
    assert!(!matches(">=1.0.0", "1.0.1-alpha"));
    assert!(!matches("*", "1.0.0-alpha"));
    // exact prerelease
    assert_range(
        "1.2.3-beta.1",
        &["1.2.3-beta.1"],
        &["1.2.3-beta.2", "1.2.3"],
    );
}

#[test]
fn build_metadata_ignored() {
    assert!(matches("1.2.3", "1.2.3+build.5"));
    assert_range("^1.2.3", &["1.2.3+sha.abc"], &[]);
}

#[test]
fn invalid_ranges_error() {
    for bad in ["=>1.2.3", "1.2.3.4.5", ">=", "~>", "1.2.3 - 2.0.0 - 3.0.0"] {
        assert!(Range::parse(bad).is_err(), "{bad} should fail");
    }
}

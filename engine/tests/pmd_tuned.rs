//! PMD's rules on comments, names, the order and shape of members, `final`, and large or coupled classes, at their
//! defaults and with the properties a ruleset sets. `expected/tuned/` holds what PMD reported, written by
//! `parity/pmd-coded-expected.py`.
mod pmd_rows;
mod pmd_variants;

use pmd_rows::Fixture;

const FIXTURE: Fixture = Fixture("tuned");
/// The files of the fixture.
const FILES: usize = 47;

#[test]
fn tuned_rules_report_what_pmd_reports_with_their_properties_set() {
    for name in ["set", "off"] {
        assert_eq!(FIXTURE.found(name), FIXTURE.expected(name), "{name}");
    }
}

/// PMD takes `label()` for an override of the static method of an interface, listed as a known upstream bug in
/// `docs/internals/engine/java.md`.
#[test]
fn tuned_rules_report_what_pmd_reports_at_the_defaults_but_for_its_bug() {
    let mut right = FIXTURE.expected("defaults");
    let message = "Public method and constructor comments are required";
    right.push((
        "Overrides.java".into(),
        "CommentRequired".into(),
        2,
        116,
        message.into(),
    ));
    right.sort();
    assert_eq!(FIXTURE.found("defaults"), right);
}

#[test]
fn a_property_the_engine_does_not_read_hands_the_rule_back() {
    pmd_variants::check(&FIXTURE, &["set", "off"], FILES);
}

//! PMD's rules on boxing, casts, diamonds and calls on objects reached through others, at their defaults and with the
//! property a ruleset sets. `expected/conversions/` holds what PMD reported, written by `parity/pmd-coded-expected.py`.
mod pmd_bugs;
mod pmd_rows;
mod pmd_variants;

use pmd_rows::Fixture;

const FIXTURE: Fixture = Fixture("conversions");
/// The files of the fixture.
const FILES: usize = 8;

#[test]
fn conversion_rules_report_what_pmd_reports_with_their_properties_set() {
    assert_eq!(FIXTURE.found("set"), FIXTURE.expected("set"));
}

/// `defaults-pmd-wrong.json` and `defaults-pmd-missed.json` hold what PMD gets wrong and what is right instead, listed
/// as known upstream bugs in `docs/internals/engine/java.md`.
#[test]
fn conversion_rules_report_what_pmd_reports_at_the_defaults_but_for_its_bugs() {
    assert_eq!(FIXTURE.found("defaults"), pmd_bugs::corrected(&FIXTURE, "defaults"));
}

#[test]
fn a_property_the_engine_does_not_read_hands_the_rule_back() {
    pmd_variants::check(&FIXTURE, &["set", "defaults"], FILES);
}

/// PMD stops with a stack overflow on this file, and reports nothing for any other.
#[test]
fn types_that_name_each_other_without_end_are_compared_up_to_a_limit() {
    let rules = pmd_rows::tests().join("rules/conversions/defaults.json");
    let endless = Fixture("endless");
    assert_eq!(endless.rows(&endless.report(&rules, "endless")), Vec::new());
}

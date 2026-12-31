//! PMD's rules on how variables, exceptions, assertions, beans and imports are used, at their defaults and with the
//! properties a ruleset sets. `expected/usage/` holds what PMD reported, written by `parity/pmd-coded-expected.py` with
//! the compiled `fixtures/pmd-usage/stubs/` as the class path.
mod pmd_rows;
mod pmd_variants;

use pmd_rows::Fixture;

const FIXTURE: Fixture = Fixture("usage");
/// The files of the fixture.
const FILES: usize = 30;

#[test]
fn usage_rules_report_what_pmd_reports_with_their_properties_set() {
    assert_eq!(FIXTURE.found("set"), FIXTURE.expected("set"));
}

/// `defaults-pmd-wrong.json` and `defaults-pmd-missed.json` hold what PMD gets wrong and what is right instead, listed
/// as known upstream bugs in `docs/internals/engine/java.md`.
#[test]
fn usage_rules_report_what_pmd_reports_at_the_defaults_but_for_its_bugs() {
    let (mut right, wrong) = (FIXTURE.expected("defaults"), FIXTURE.expected("defaults-pmd-wrong"));
    let before = right.len();
    right.retain(|row| !wrong.contains(row));
    assert_eq!(before - right.len(), wrong.len());
    right.extend(FIXTURE.expected("defaults-pmd-missed"));
    right.sort();
    assert_eq!(FIXTURE.found("defaults"), right);
}

#[test]
fn a_property_the_engine_does_not_read_hands_the_rule_back() {
    pmd_variants::check(&FIXTURE, &["set", "defaults"], FILES);
}

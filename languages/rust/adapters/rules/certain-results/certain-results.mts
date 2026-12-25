import { RUST_RULES_TOOL } from '../../../catalog/rust-config.mts';
import { CERTAIN_RESULT, CERTAIN_RESULT_IN_TESTS } from '../../../catalog/rules/rule-ids.mts';
import type { Diagnostic, FindingRow } from '../../rust-types.mts';

const ANSWERED = new Set(['expect_used', 'unwrap_used', 'let_underscore_must_use']);

type Place = {
  readonly file: string;
  readonly line?: number | undefined;
  readonly column?: number | undefined;
};

function placeOf({ file, line, column }: Place): string {
  return `${file}:${String(line)}:${String(column)}`;
}

/** Whether a rule of the engine marks a result with no failure to answer. */
export function isCertain(rule: string): boolean {
  return rule === CERTAIN_RESULT || rule === CERTAIN_RESULT_IN_TESTS;
}

/** The places of the engine's marks. */
export function certainPlaces(found: readonly FindingRow[]): ReadonlySet<string> {
  return new Set(
    found
      .filter(({ tool, rule }) => tool === RUST_RULES_TOOL && isCertain(rule))
      .map(({ path, location }) => placeOf({ file: path, ...location })),
  );
}

/**
 * Whether clippy asks for an answer to a result that has no failure: a regular expression that
 * compiles, text written into a `String`, or a scratch file removed in a test. The mark and clippy
 * give the start of the same expression or statement, so another call on the line stays.
 */
export function asksForCertain(diagnostic: Diagnostic, places: ReadonlySet<string>): boolean {
  return ANSWERED.has(diagnostic.rule) && places.has(placeOf(diagnostic));
}

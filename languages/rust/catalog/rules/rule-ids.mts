import { CODE_RULES } from './code-rules.mts';
import { LIBRARY_RULES } from './library-rules.mts';

export const RUST_RULES = [...CODE_RULES, ...LIBRARY_RULES];

export const RUST_PRESET_RULE_IDS: readonly string[] = RUST_RULES.filter(
  ({ heldBack }) => heldBack === undefined,
).map(({ rule }) => rule);

/** The rules whose findings are listed and never fail the run. */
export const RUST_REPORT_ONLY_RULE_IDS: readonly string[] = RUST_RULES.filter(
  ({ reportOnly }) => reportOnly === true,
).map(({ rule }) => rule);

/** The rules that judge test code, which every other rule leaves out. */
export const RUST_TEST_RULE_IDS: readonly string[] = [
  'no-moving-image-in-tests',
  'no-shared-temp-path-in-tests',
  'no-test-without-assertion',
  'no-sleep-before-assertion-in-tests',
  'no-inherited-git-environment-in-tests',
];

/**
 * Places the engine marks for the preset, no findings: a result with no failure to answer, in
 * production code and in test code.
 */
export const CERTAIN_RESULT = '_CertainResult';
export const CERTAIN_RESULT_IN_TESTS = `${CERTAIN_RESULT}-in-tests`;

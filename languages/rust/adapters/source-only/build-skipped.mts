import { textOf } from '../../../../shared/values/readers.mts';
import {
  RUST_ANALYZER_NAME,
  RUST_BUILD_PART,
  RUST_DEPENDENCIES_ANALYZER_NAME,
  RUST_MUTATION_ANALYZER_NAME,
  RUST_TESTS_ANALYZER_NAME,
} from '../../catalog/rust-config.mts';
import type { FindingRow } from '../rust-types.mts';

export const BUILD_SKIPPED_RULE = 'build-skipped';

const SKIPPED_STEPS: Readonly<Record<string, string>> = {
  [RUST_ANALYZER_NAME]: 'rustc, clippy and rustfmt',
  [RUST_TESTS_ANALYZER_NAME]: 'the tests, coverage and CRAP',
  [RUST_MUTATION_ANALYZER_NAME]: 'mutation testing',
  [RUST_DEPENDENCIES_ANALYZER_NAME]: 'cargo-deny and cargo-machete',
};

/**
 * The note a source-only run (`"disable": ["build"]`) leaves for the steps of a part that need
 * cargo, so a passing source-only run is never read as a full pass. The report lists it under the
 * notices.
 */
export function buildSkipped(part: string): FindingRow {
  return {
    tool: part,
    rule: BUILD_SKIPPED_RULE,
    path: '.',
    identity: BUILD_SKIPPED_RULE,
    message: [
      `Source-only run: "${RUST_BUILD_PART}" is in "disable", so ${textOf(SKIPPED_STEPS[part])}`,
      'did not run (they need cargo and a build).',
      `Remove "${RUST_BUILD_PART}" from "disable" for a full run before you finish.`,
    ].join(' '),
    classification: 'descriptive',
  };
}

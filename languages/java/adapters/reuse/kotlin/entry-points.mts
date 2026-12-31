import { sharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type { ReuseUsage } from '../jvm-reuse-types.mts';

const ENTRY_POINTS_TOOL = 'entry-points';
const ENTRY_POINT_RULES = ['public-alternative-bypass'];

/** The Kotlin files that read a type past the `typealias` that passes it on. */
export function entryPointFindings(usage: ReuseUsage, exceptions: unknown): JavaFinding[] {
  return sharedFactFindings(usage, {
    language: 'kotlin',
    analyzerName: ENTRY_POINTS_TOOL,
    rules: ENTRY_POINT_RULES,
    policy: { exceptions },
  }).filter(({ path: file }) => file.endsWith('.kt'));
}

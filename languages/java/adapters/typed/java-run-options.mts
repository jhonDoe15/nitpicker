import type { TrackedFinding } from '../../../../core/diff/comparison/model/finding-types.mts';
import type { JavaEnvironment, JavaFinding, JavaPolicy, JavaSpawn } from './java-values.mts';
import { fieldOf, numberOr } from '../../../../shared/values/readers.mts';

export type TimeBudget = { readonly commandTimeoutMs: number; readonly analyzerTimeoutMs: number };

export type JavaBudget = {
  readonly commandTimeoutMs?: number;
  readonly analyzerTimeoutMs?: number;
  readonly mavenCommandTimeoutMs?: number;
  readonly pitDeadlineMs?: number;
};
type Writer = { readonly write: (text: string) => unknown };
export type JavaRunOptions = {
  readonly gradle?: string | undefined;
  readonly maven?: string | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly initScript?: string | undefined;
  readonly environment?: JavaEnvironment | undefined;
  readonly policy?: JavaPolicy | undefined;
  readonly budget?: JavaBudget | undefined;
  readonly reportDirectory?: string | undefined;
  readonly warn?: Writer | undefined;
  readonly resolveOverlaps?:
    ((findings: readonly TrackedFinding[]) => readonly TrackedFinding[]) | undefined;
};
export type JavaReport = {
  readonly findings: readonly JavaFinding[];
  readonly imports: unknown;
  readonly testsFailures?: unknown;
  readonly notAffected?: unknown;
  readonly runNotes: readonly { readonly tool: string; readonly message: string }[];
};

export function budgetOf(value: unknown): TimeBudget {
  return {
    commandTimeoutMs: numberOr(fieldOf(value, 'commandTimeoutMs'), 0),
    analyzerTimeoutMs: numberOr(fieldOf(value, 'analyzerTimeoutMs'), 0),
  };
}

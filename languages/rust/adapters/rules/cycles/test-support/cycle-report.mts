import type { FindingRow, RustPolicy } from '../../../rust-types.mts';
import { engineRuleFindings } from '../../test-support/engine-report.mts';

const CYCLE_RULES = ['package-cycle', 'feature-cycle'];

type Files = Readonly<Record<string, string>>;

export function cycleFindings(files: Files, policy: RustPolicy = {}): FindingRow[] {
  return engineRuleFindings(files, policy).filter(({ rule }) => CYCLE_RULES.includes(rule));
}

export function cycles(files: Files, policy: RustPolicy = {}): string[] {
  return cycleFindings(files, policy).map(
    ({ rule, path: file, identity }) => `${rule} ${file} ${identity}`,
  );
}

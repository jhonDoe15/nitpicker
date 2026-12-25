import { runEngineOnSamples as runEngineOnSamplesUntyped } from '../../../effects/test-support/engine-samples.mts';

type EngineViolation = {
  readonly rule: string;
  readonly className: string;
  readonly fileName: string;
  readonly line: number;
  readonly firstLine: number;
  readonly method: string;
  readonly job?: string;
  readonly entity?: string;
  readonly column?: string;
  readonly flag?: string;
  readonly declared?: number;
  readonly total?: number;
};
type EngineFact = {
  readonly fileName: string;
  readonly verdict: string;
  readonly line: number;
  readonly kind: string;
  readonly form: string;
};
export type EngineReport = {
  readonly classes: number;
  readonly skipped: number;
  readonly unreadableLibraries: number;
  readonly unresolved: { readonly supertypes: number };
  readonly violations: readonly EngineViolation[];
  readonly covered: readonly EngineFact[];
  readonly degraded: unknown;
};
function isEngineReport(value: unknown): value is EngineReport {
  return typeof value === 'object' && value !== null && 'violations' in value && 'covered' in value;
}

export function runEngineOnSamples(environment: NodeJS.ProcessEnv): {
  work: string;
  report: EngineReport;
} {
  const { work, report } = runEngineOnSamplesUntyped(environment);
  if (!isEngineReport(report)) {
    throw new TypeError('The effects engine wrote no report');
  }
  return { work, report };
}

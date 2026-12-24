import { existsSync } from 'node:fs';
import { analyzerNameOf } from '../../../../../shared/values/analyzers.mts';
import type { AnalyzerRun } from '../../../execution/run-analyzers.mts';

export function baselineOf(baseProjectRoot: string): string | undefined {
  return existsSync(baseProjectRoot) ? baseProjectRoot : undefined;
}

export function runWithoutProject(analyzers: readonly unknown[]): AnalyzerRun {
  return {
    reports: new Map(analyzers.map((analyzer) => [analyzerNameOf(analyzer), { findings: [] }])),
    timings: new Map(),
    toolErrors: [],
    skipped: new Map(),
    metadata: new Map(),
  };
}

import path from 'node:path';
import type { MutationReport } from '../../quality-areas/typed/mutation.mts';

export function tsconfigPathOf(root: string): string {
  return path.join(root, 'tsconfig.json');
}

export function statusesOf(report: MutationReport, file = 'src/main.ts'): string[] {
  return (report.files?.[file]?.mutants ?? []).map(({ status }) => status);
}

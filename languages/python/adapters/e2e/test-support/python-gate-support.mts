import { expect } from 'vitest';
import type { Finding, GateResult, Sarif } from './python-e2e-types.mts';
import { summarize } from './python-e2e-support.mts';

export function enforceable(result: Pick<GateResult, 'json'>): string[] {
  return summarize(
    result
      .json('new-findings.json')
      .filter(({ classification }: Finding) => classification === 'enforceable'),
  );
}

export function withoutMutants(summaries: readonly string[]): string[] {
  return summaries.filter((summary) => !summary.startsWith('mutmut '));
}

function isCountLine(row: string): boolean {
  return row.startsWith('  by area: ') || row.startsWith('  by label: ');
}

function isMutantRow(row: string): boolean {
  return row.trim() === 'Tests:' || row.includes('[mutmut/');
}

export function reportedLines(text: string): string[] {
  const lines = text.split('\n');
  const start = lines.findIndex((line) => line.startsWith('✖ '));
  const section = lines.slice(start + 1);
  const end = section.findIndex((line) => !line.startsWith('  '));
  return section
    .slice(0, end)
    .filter((row) => !(isCountLine(row) || isMutantRow(row)))
    .map((row) => row.trim());
}

export const EXCEPTION_HINT =
  'If a finding is right as it is, the full diagnostics hold the exception to add, after "If this is intended".';

export const GATE_PACKAGES = ['coverage', 'mutmut', 'pytest', 'mypy'];

export const parseSarif: (text: string) => Sarif = JSON.parse;

export function anyString(): unknown {
  const matcher: unknown = expect.any(String);
  return matcher;
}

export function stringMatching(pattern: RegExp): unknown {
  const matcher: unknown = expect.stringMatching(pattern);
  return matcher;
}

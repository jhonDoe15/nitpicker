import { expect } from 'vitest';
import type { Finding, GateResult, Sarif } from './python-e2e-types.mts';
import { summarize } from './python-e2e-support.mts';

const ROUTE_START = 'If this is intended';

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

export function exceptionRoutes(result: Pick<GateResult, 'json'>): string[] {
  return result
    .json('new-findings.json')
    .filter(({ classification, tool }) => classification === 'enforceable' && tool !== 'mutmut')
    .filter(({ message }) => message.includes(ROUTE_START))
    .map(({ path, location, message }) =>
      [path, location.line, location.column]
        .filter((part) => part !== undefined)
        .join(':')
        .concat(' ', message.slice(message.indexOf(ROUTE_START))),
    )
    .sort();
}

export function pythonExceptionRoute(rule: string, place: string): string {
  const [file = ''] = place.split(':');
  return (
    `${place} ${ROUTE_START}, add {"rule":"${rule}","paths":["${file}"],"reason":"..."} ` +
    'to "python.exceptions" in nitpicker.config.json.'
  );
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

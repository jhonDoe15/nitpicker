import { describe, expect, it } from 'vitest';
import { bareReport } from '../test-support/bare-report.mts';
import { renderConsoleSummary } from '../summary.mts';

describe('a finding repeated in one file', () => {
  it('lists no lines when one of its occurrences has none', () => {
    const repeated = {
      tool: 'lint',
      rule: 'r',
      path: 'src/a.ts',
      message: 'Bad.',
      classification: 'enforceable',
    };
    const lines = renderConsoleSummary(
      bareReport({ newFindings: [{ ...repeated, location: { line: 1 } }, repeated] }),
      { color: false, details: true },
    ).split('\n');

    expect(lines.filter((line) => line.includes('lint/r'))).toEqual([
      '  lint/r src/a.ts (2 times)',
    ]);
  });
});

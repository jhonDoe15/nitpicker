import { describe, expect, it } from 'vitest';
import { evaluateStructure } from '../structure.mts';

function unit(name: string, start: number, lines: number) {
  return { file: 'Job.java', name, start, end: start + lines - 1, lines, sourceHash: name };
}

function reported(functions: readonly object[]): string[] {
  return evaluateStructure({ functions }, 'structure')
    .filter((finding) => finding.rule === 'function-lines-limit')
    .map((finding) => `${String(finding.symbol)} ${/\d+/u.exec(finding.message)?.[0] ?? ''}`);
}

describe('long lambdas nested in functions', () => {
  it('reports only the outermost function that is over the limit', () => {
    const units = [
      unit('start', 1, 61),
      unit('start.<lambda>', 2, 58),
      unit('start.<lambda>.<lambda>', 3, 52),
    ];
    expect(reported(units)).toEqual(['start 61']);
  });

  it('reports no new function when a change shortens both without reaching the limit', () => {
    const base = [unit('start', 1, 61), unit('start.<lambda>', 2, 58)];
    const head = [unit('start', 1, 52), unit('start.<lambda>', 2, 49)];
    expect(reported(base)).toEqual(['start 61']);
    expect(reported(head)).toEqual(['start 52']);
  });

  it('reports a long lambda in a function within the limit', () => {
    const units = [unit('start', 1, 50), unit('other', 60, 80), unit('start.<lambda>', 2, 55)];
    expect(reported(units)).toEqual(['other 80', 'start.<lambda> 55']);
  });

  it('keeps the outer one of two units on the same lines', () => {
    const units = [unit('make', 1, 55), unit('make.<lambda>', 1, 55)];
    expect(reported(units)).toEqual(['make 55']);
  });

  it('keeps units of different files apart', () => {
    const units = [unit('start', 1, 60), { ...unit('other.<lambda>', 2, 55), file: 'B.java' }];
    expect(reported(units)).toEqual(['start 60', 'other.<lambda> 55']);
  });
});

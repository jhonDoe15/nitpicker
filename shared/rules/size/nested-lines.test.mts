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
  it('reports only the innermost unit that is over the limit', () => {
    const units = [
      unit('start', 1, 61),
      unit('start.<lambda>', 2, 58),
      unit('start.<lambda>.<lambda>', 3, 52),
    ];
    expect(reported(units)).toEqual(['start.<lambda>.<lambda> 52']);
  });

  it('still reports a function that is long in its own statements', () => {
    const units = [unit('start', 1, 130), unit('start.<lambda>', 2, 55)];
    expect(reported(units)).toEqual(['start 76', 'start.<lambda> 55']);
  });

  it('counts a lambda that is not itself over the limit', () => {
    const units = [unit('start', 1, 60), unit('start.<lambda>', 2, 40)];
    expect(reported(units)).toEqual(['start 60']);
  });

  it('subtracts a lambda spanning the same lines as its function', () => {
    const units = [unit('make', 1, 55), unit('make.<lambda>', 1, 55)];
    expect(reported(units)).toEqual(['make.<lambda> 55']);
  });

  it('keeps units of different files apart', () => {
    const units = [unit('start', 1, 60), { ...unit('other.<lambda>', 2, 55), file: 'B.java' }];
    expect(reported(units)).toEqual(['start 60', 'other.<lambda> 55']);
  });
});

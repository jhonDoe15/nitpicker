import { describe, expect, it } from 'vitest';
import { type Allowance, type Signal, type Verdict, standardsExit } from './standards-verdict.mts';

const SITE: Signal = { file: 'src/a.ts', rule: 'internal-mock', source: 'vi.mock(helper)' };
const UNPARSED: Signal = { ...SITE, rule: 'unparsed-file', unparsed: true };

function run(overrides: Partial<Verdict>) {
  const out: string[] = [];
  const err: string[] = [];
  const seen: (readonly Signal[])[] = [];
  const verdict: Verdict = {
    collected: { value: [SITE, UNPARSED], runNotes: [], failures: [] },
    architecture: () => [{ ...SITE, file: 'src/b.ts' }],
    regressionsOf: (signals) => {
      seen.push(signals);
      return [];
    },
    ...overrides,
  };
  const code = standardsExit(verdict, {
    out: (text) => out.push(text),
    err: (text) => err.push(text),
  });
  return { code, out, err, seen };
}

describe('the coding standards verdict', () => {
  it('passes when no checked signal is a regression, leaving unparsed files out', () => {
    expect(run({})).toEqual({
      code: 0,
      out: ['Coding standards passed.\n'],
      err: [],
      seen: [[SITE, { ...SITE, file: 'src/b.ts' }]],
    });
  });

  it('prints run notes and stops with 2 when an engine step failed', () => {
    const collected = {
      value: [SITE],
      runNotes: [{ message: 'a note' }],
      failures: [{ message: 'a failure' }],
    };

    expect(run({ collected })).toEqual({
      code: 2,
      out: [],
      err: ['a note\n', 'a failure\n'],
      seen: [],
    });
  });

  it('lists each regression and fails with 1', () => {
    const regression: Allowance = { ...SITE, count: 2 };

    expect(run({ regressionsOf: () => [regression] })).toEqual({
      code: 1,
      out: [],
      err: [
        'src/a.ts internal-mock vi.mock(helper) count: 2\n',
        'Coding standards failed. Fix the new sites; do not expand the legacy allowance.\n',
      ],
      seen: [],
    });
  });
});

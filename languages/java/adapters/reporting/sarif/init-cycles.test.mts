import { describe, expect, it } from 'vitest';
import type { SarifResult } from '../../jpa/jpa-types.mts';
import { withInitCyclesGrouped } from './init-cycles.mts';

const RULE = 'IC_INIT_CIRCULARITY';

function circular(first: string, second: string, uri: string): SarifResult {
  return {
    ruleId: RULE,
    message: {
      text: `Initialization circularity between ${first} and ${second}`,
      arguments: [first, second],
    },
    locations: [{ physicalLocation: { artifactLocation: { uri } } }],
  };
}

function resultsOf(results: readonly SarifResult[]): readonly SarifResult[] {
  return withInitCyclesGrouped({ runs: [{ results }] }).runs?.[0]?.results ?? [];
}

describe('withInitCyclesGrouped', () => {
  it('reports a cycle through a locator once, naming every class in it', () => {
    const other = { ruleId: 'URF_UNREAD_FIELD', message: { text: 'unread' } };
    const grouped = resultsOf([
      circular('p.Services', 'p.Alpha', 'p/Alpha.java'),
      other,
      circular('p.Services', 'p.Beta', 'p/Beta.java'),
      circular('p.Alpha', 'p.Beta', 'p/Beta.java'),
    ]);
    expect(grouped).toEqual([
      {
        ...circular('p.Alpha', 'p.Beta', 'p/Beta.java'),
        message: {
          text: 'Initialization circularity among 3 classes: p.Alpha, p.Beta, p.Services',
          arguments: ['p.Alpha', 'p.Beta', 'p.Services'],
        },
        partialFingerprints: { 'nitpicker/subject': 'p.Alpha p.Beta p.Services' },
      },
      other,
    ]);
  });

  it('gives the cycle one identity and place whatever order the pairs come in', () => {
    const pairs = [
      circular('p.Services', 'p.Alpha', 'p/Alpha.java'),
      circular('p.Services', 'p.Beta', 'p/Beta.java'),
      circular('p.Alpha', 'p.Beta', 'p/Beta.java'),
    ];
    const [forward] = resultsOf(pairs);
    const [backward] = resultsOf(
      [...pairs].reverse().map((pair) => ({
        ...pair,
        partialFingerprints: { 'nitpicker/subject': 'first pair' },
      })),
    );
    expect(backward?.partialFingerprints).toEqual(forward?.partialFingerprints);
    expect(backward?.locations).toEqual(forward?.locations);
    expect(backward?.message).toEqual(forward?.message);
  });

  it('gives a cycle that gains a class a new identity', () => {
    const [before] = resultsOf([
      circular('p.Services', 'p.Alpha', 'p/Alpha.java'),
      circular('p.Services', 'p.Beta', 'p/Beta.java'),
    ]);
    const [after] = resultsOf([
      circular('p.Services', 'p.Alpha', 'p/Alpha.java'),
      circular('p.Services', 'p.Beta', 'p/Beta.java'),
      circular('p.Services', 'p.Gamma', 'p/Gamma.java'),
    ]);
    expect(before?.partialFingerprints).toEqual({
      'nitpicker/subject': 'p.Alpha p.Beta p.Services',
    });
    expect(after?.partialFingerprints).toEqual({
      'nitpicker/subject': 'p.Alpha p.Beta p.Gamma p.Services',
    });
  });

  it('keeps two unrelated cycles apart', () => {
    const grouped = resultsOf([
      circular('p.A', 'p.B', 'p/A.java'),
      circular('q.C', 'q.D', 'q/C.java'),
    ]);
    expect(grouped.map((result) => result.message?.arguments)).toEqual([
      ['p.A', 'p.B'],
      ['q.C', 'q.D'],
    ]);
  });

  it('reads the classes from the text without arguments and leaves an unreadable finding alone', () => {
    const fromText = {
      ruleId: RULE,
      message: { text: 'Initialization circularity between p.A and p.B.' },
    };
    const unreadable = { ruleId: RULE, message: { text: 'Initialization circularity' } };
    const bare = { ruleId: RULE };
    const grouped = resultsOf([fromText, circular('p.B', 'p.A', 'p/B.java'), unreadable, bare]);
    expect(grouped.map((result) => result.message?.arguments)).toEqual([
      ['p.A', 'p.B'],
      undefined,
      undefined,
    ]);
  });

  it('passes a log without runs or results through', () => {
    expect(withInitCyclesGrouped({})).toEqual({ runs: [] });
    expect(withInitCyclesGrouped({ runs: [{}] })).toEqual({ runs: [{ results: [] }] });
  });
});

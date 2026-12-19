import { describe, expect, it } from 'vitest';
import type { SarifResult } from '../../../jpa/jpa-types.mts';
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
      circular('p.Axle', 'p.Gear', 'p/Gear.java'),
      other,
      circular('p.Axle', 'p.Lever', 'p/Lever.java'),
      circular('p.Gear', 'p.Lever', 'p/Lever.java'),
    ]);
    expect(grouped).toEqual([
      {
        ...circular('p.Axle', 'p.Gear', 'p/Gear.java'),
        message: {
          text: 'Initialization circularity among 3 classes: p.Axle, p.Gear, p.Lever',
          arguments: ['p.Axle', 'p.Gear', 'p.Lever'],
        },
        partialFingerprints: { 'nitpicker/subject': 'p.Axle p.Gear p.Lever' },
      },
      other,
    ]);
  });

  it('gives the cycle one identity and place whatever order the pairs come in', () => {
    const pairs = [
      circular('p.Axle', 'p.Gear', 'p/Gear.java'),
      circular('p.Axle', 'p.Lever', 'p/Lever.java'),
      circular('p.Gear', 'p.Lever', 'p/Lever.java'),
    ];
    const [forward] = resultsOf(pairs);
    const [backward] = resultsOf(
      [...pairs].reverse().map((pair) => ({
        ...pair,
        partialFingerprints: { 'nitpicker/subject': 'first pair' },
      })),
    );
    expect(backward?.['partialFingerprints']).toEqual(forward?.['partialFingerprints']);
    expect(backward?.locations).toEqual(forward?.locations);
    expect(backward?.message).toEqual(forward?.message);
  });

  it('places a pair reported twice the same way whatever order the copies come in', () => {
    const copies = [
      circular('p.Gear', 'p.Lever', 'p/Gear.java'),
      circular('p.Lever', 'p.Gear', 'p/Lever.java'),
      circular('p.Gear', 'p.Lever', 'p/Gear.java'),
      {
        ruleId: 'IC_INIT_CIRCULARITY',
        message: { text: 'Initialization circularity between p.Gear and p.Lever' },
      },
    ];
    const [forward] = resultsOf(copies);
    const [backward] = resultsOf([...copies].reverse());
    expect(forward?.locations).toEqual([
      { physicalLocation: { artifactLocation: { uri: 'p/Gear.java' } } },
    ]);
    expect(backward).toEqual(forward);
  });

  it('gives a cycle that gains a class a new identity', () => {
    const [before] = resultsOf([
      circular('p.Axle', 'p.Gear', 'p/Gear.java'),
      circular('p.Axle', 'p.Lever', 'p/Lever.java'),
    ]);
    const [after] = resultsOf([
      circular('p.Axle', 'p.Gear', 'p/Gear.java'),
      circular('p.Axle', 'p.Lever', 'p/Lever.java'),
      circular('p.Axle', 'p.Pulley', 'p/Pulley.java'),
    ]);
    expect(before?.['partialFingerprints']).toEqual({
      'nitpicker/subject': 'p.Axle p.Gear p.Lever',
    });
    expect(after?.['partialFingerprints']).toEqual({
      'nitpicker/subject': 'p.Axle p.Gear p.Lever p.Pulley',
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

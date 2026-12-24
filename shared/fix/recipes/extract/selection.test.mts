import { describe, expect, it } from 'vitest';
import { wholeCandidates } from './candidates.mts';
import { helperNameFor, nameHoles } from './names.mts';
import { dedentedToLeast } from './text.mts';

type Unit = { file: string; name: string; start: number; end: number };

function unit(file: string, name: string, start: number): Unit {
  return { file, name, start, end: start + 4 };
}

function match(pair: [Unit, Unit], finding: object = {}): unknown {
  return { pair, finding: { verdict: 'same', ...finding } };
}

function outcome(found: unknown, crossFile = false): string[] {
  const { notes, candidates } = wholeCandidates([found], { crossFile, textProof: false });
  return [...notes, ...candidates.map(({ first, second }) => `${first.name} ${second.name}`)];
}

const HERE = unit('src/a.ts', 'one', 1);
const BELOW = unit('src/a.ts', 'two', 10);
const NOTE = '--fix left src/a.ts:1 near-duplicate: ';
const REWRITTEN = `${NOTE}the copies match only after their code is rewritten`;

describe('wholeCandidates', () => {
  it.each([
    [
      'different files',
      unit('src/b.ts', 'two', 1),
      false,
      `${NOTE}the copies are in different files`,
    ],
    [
      'different folders',
      unit('lib/b.ts', 'two', 1),
      true,
      `${NOTE}the copies are in different folders`,
    ],
    ['one folder', unit('src/b.ts', 'two', 1), true, 'one two'],
  ])('decides on copies in %s', (_, other, crossFile, expected) => {
    expect(outcome(match([HERE, other]), crossFile)).toEqual([expected]);
  });

  it.each([{ proof: 'solver' }, { rewritten: true }])(
    'declines a match that holds only after rewriting: %j',
    (finding) => {
      expect(outcome(match([HERE, BELOW], finding))).toEqual([REWRITTEN]);
    },
  );

  it('declines a copy that contains the other', () => {
    expect(outcome(match([HERE, unit('src/a.ts', 'inner', 2)]))).toEqual([
      `${NOTE}one copy contains the other`,
    ]);
  });
});

describe('helper names', () => {
  it('falls back to sharedBody when the label has no usable name', () => {
    expect(helperNameFor('Box.123()', new Set())).toBe('sharedBody');
  });

  it('names no hole once every candidate name is taken', () => {
    const numbered = Array.from({ length: 98 }, (_, index) => `xValue${String(index + 2)}`);
    const taken = ['x', 'xValue', ...numbered];

    expect(nameHoles([{}], taken, () => 'x')).toBeUndefined();
  });
});

describe('dedentedToLeast', () => {
  it('keeps a single line as it is', () => {
    expect(dedentedToLeast('  return 1;')).toBe('  return 1;');
  });
});

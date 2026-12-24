import { describe, expect, it } from 'vitest';
import { identifier } from '../../near-duplicates/test-support/trees.mts';
import { make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import type { NearFinding } from '../../near-duplicates/engine.mts';
import type { FactUnit } from '../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from './near-duplicates.mts';

const CONTEXT = { analyzerName: 'reuse', isExcepted: () => false };

function unit(name: string, start: number): FactUnit {
  const tree = make('function', [identifier(name)]);
  return { file: 'a.ts', name, start, end: start + 1, tokens: 1, final: false, tree };
}

const UNITS = [unit('one', 1), unit('two', 10)];

function described(found: Partial<NearFinding>): string {
  const finding: NearFinding = {
    verdict: 'parameterizable',
    identity: 'pair',
    templateHash: 'hash',
    units: ['a.ts#one', 'a.ts#two'],
    template: make('function'),
    parameters: [],
    renames: [],
    sharedNodes: 1,
    rewritten: false,
    ...found,
  };
  const [result] = nearDuplicateFindings(UNITS, CONTEXT, { search: () => [finding] });
  return result?.message.split('. ')[0] ?? '';
}

function differing(a: TreeNode, b: TreeNode): string {
  return described({ parameters: [{ kind: 'value', deferred: false, passable: true, a, b }] });
}

const COPY = 'two is a copy of one (a.ts:1)';

describe('the values two near duplicates differ in', () => {
  it('says a side without a node has nothing', () => {
    expect(differing(make('literal', [], { value: '1' }), make('none'))).toBe(
      `${COPY} apart from 1 value (nothing / 1)`,
    );
  });

  it('shows a literal without a value as empty', () => {
    expect(differing(make('literal'), make('type', [], { value: 'int' }))).toBe(
      `${COPY} apart from 1 value (int / )`,
    );
  });

  it('cuts the prefix two names with the same source share', () => {
    const name = (value: string | undefined) =>
      make('name', [], value === undefined ? { text: 'f' } : { text: 'f', value });

    expect(differing(name('ref:a.b.x'), name(undefined))).toBe(
      `${COPY} apart from 1 value ( / a.b.x)`,
    );
  });

  it('names two literals without a value and a line by their kind', () => {
    expect(differing(make('literal'), make('literal'))).toBe(
      `${COPY} apart from 1 value (the literal / the literal)`,
    );
  });

  it('names a node without source text by its kind and line', () => {
    const call = (start: number) => make('call', [], { start });

    expect(differing(call(2), call(11))).toBe(
      `${COPY} apart from 1 value (the call on line 11 / the call on line 2)`,
    );
  });
});

describe('the proof that two near duplicates are the same', () => {
  it('is renamed names when none is recorded', () => {
    expect(described({ verdict: 'same' })).toBe(`${COPY} apart from renamed names`);
  });
});

describe('the lines two near duplicates share', () => {
  it('names a run of one line by that line', () => {
    const run = [
      { start: 1, end: 1 },
      { start: 10, end: 12 },
    ];

    expect(described({ verdict: 'partial-run', run })).toBe(
      `${COPY} in lines 10-12 here and 1 there`,
    );
  });
});

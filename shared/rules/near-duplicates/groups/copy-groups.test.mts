import { describe, expect, it } from 'vitest';
import type { NearFinding } from '../../../near-duplicates/engine.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import { firstOf } from '../../facts/test-support/fact-fixtures.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

type Named = { readonly name: string; readonly file?: string; readonly limit?: number };

const FULL_BUCKET = 16;

function unitOf({ name, file = 'src/rows.js', limit = 10 }: Named): FactUnit {
  const text = `function ${name}(store, query) {
    const rows = store.select(query.table, query.filter, ${String(limit)});
    const shown = rows.filter((row) => row.visible && !row.archived);
    audit.record(query.table, shown.length, query.user);
    return shown.map((row) => ({ id: row.id, total: row.total }));
  }`;
  const { tree } = firstOf(javascriptUnits(text, { file }));
  return { file, name, start: 1, end: 6, tokens: 10, final: false, tree };
}

function pairsOf(
  units: readonly FactUnit[],
  {
    isExcepted = () => false,
    search,
  }: {
    readonly isExcepted?: (rule: string, file: string) => boolean;
    readonly search?: () => NearFinding[];
  } = {},
): string[][] {
  return nearDuplicateFindings(
    units,
    { analyzerName: 'reuse', isExcepted: (rule, file = '') => isExcepted(rule, file) },
    search === undefined ? {} : { search },
  ).map(({ identity }) => Array.from(identity.matchAll(/#(\w+)/gu), ([, name]) => String(name)));
}

function numbered(count: number): string[] {
  return Array.from({ length: count }, (_, index) => `load${String(index + 10)}`);
}

function sameFinding(units: [string, string]): NearFinding {
  return {
    verdict: 'same',
    identity: units.join('|'),
    templateHash: '',
    units: [`src/rows.js#${units[0]}`, `src/rows.js#${units[1]}`],
    template: unitOf({ name: 'template' }).tree,
    parameters: [],
    renames: [],
    sharedNodes: 40,
    rewritten: false,
  };
}

describe('near-duplicate over groups of equal functions', () => {
  it.each([
    ['three', 3],
    ['as many as are all compared with each other', FULL_BUCKET],
    ['more than are all compared with each other', 3 * FULL_BUCKET],
  ])('reports each copy once against the first one in a group of %s', (_size, count) => {
    const [first, ...others] = numbered(count);

    expect(pairsOf(numbered(count).map((name) => unitOf({ name })))).toEqual(
      others.map((name) => [first, name]),
    );
  });

  it('keeps every pair of copies that differ in a value from pair to pair', () => {
    const units = [
      unitOf({ name: 'a', limit: 1 }),
      unitOf({ name: 'b', limit: 2 }),
      unitOf({ name: 'c', limit: 3 }),
    ];

    expect(pairsOf(units)).toEqual([
      ['a', 'b'],
      ['a', 'c'],
      ['b', 'c'],
    ]);
  });

  it('keeps the pairs with a function that differs in a value from an equal group', () => {
    const units = [
      ...['a', 'b', 'c'].map((name) => unitOf({ name })),
      unitOf({ name: 'd', limit: 2 }),
    ];

    expect(pairsOf(units)).toEqual([
      ['a', 'b'],
      ['a', 'c'],
      ['a', 'd'],
      ['b', 'd'],
      ['c', 'd'],
    ]);
  });

  it.each([
    [
      'first',
      [
        ['a', 'b'],
        ['a', 'c'],
        ['a', 'd'],
      ],
    ],
    [
      'last',
      [
        ['a', 'd'],
        ['b', 'd'],
        ['c', 'd'],
      ],
    ],
  ])('loses no pair when all are copies of the %s one but not of each other', (_place, pairs) => {
    const units = ['a', 'b', 'c', 'd'].map((name, index) => unitOf({ name, limit: index }));
    const search = () => pairs.map(([left = '', right = '']) => sameFinding([left, right]));

    expect(pairsOf(units, { search })).toEqual(pairs);
  });

  it('still names each copy when the file of the first one is excepted', () => {
    const units = [
      unitOf({ name: 'a', file: 'src/legacy.js' }),
      ...['b', 'c', 'd'].map((name) => unitOf({ name })),
    ];

    expect(pairsOf(units, { isExcepted: (_rule, file) => file === 'src/legacy.js' })).toEqual([
      ['b', 'c'],
      ['b', 'd'],
    ]);
  });

  it('still names both platform variants that are copies of a third function', () => {
    const variant = (set: string) =>
      unitOf({ name: 'read', file: `core/src/${set}Main/kotlin/net/Read.kt` });
    const units = [variant('jvm'), variant('native'), unitOf({ name: 'z', file: 'src/z.kt' })];

    expect(pairsOf(units)).toEqual([
      ['read', 'z'],
      ['read', 'z'],
    ]);
  });

  it('keeps a finding whose two functions have one name', () => {
    const units = ['a', 'b'].map((name) => unitOf({ name }));
    const search = () => [sameFinding(['a', 'b']), sameFinding(['b', 'b'])];

    expect(pairsOf(units, { search })).toEqual([
      ['a', 'b'],
      ['b', 'b'],
    ]);
  });

  it('reports against the first copy when the units come in another order', () => {
    const units = ['c', 'a', 'b'].map((name) => unitOf({ name }));

    expect(pairsOf(units)).toEqual([
      ['a', 'b'],
      ['a', 'c'],
    ]);
  });
});

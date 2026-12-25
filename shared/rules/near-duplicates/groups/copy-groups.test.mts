import { describe, expect, it } from 'vitest';
import type { NearFinding } from '../../../near-duplicates/engine.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import { firstOf } from '../../facts/test-support/fact-fixtures.mts';
import type { Finding } from '../../../values/findings.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

type Named = {
  readonly name: string;
  readonly file?: string;
  readonly limit?: number;
  readonly table?: string;
  readonly user?: string;
};

const FULL_BUCKET = 16;

function unitOf({
  name,
  file = 'src/rows.js',
  limit = 10,
  table = 'query.table',
  user = 'query.user',
}: Named): FactUnit {
  const text = `function ${name}(store, query) {
    const rows = store.select(${table}, query.filter, ${String(limit)});
    const shown = rows.filter((row) => row.visible && !row.archived);
    audit.record(query.table, shown.length, ${user});
    return shown.map((row) => ({ id: row.id, total: row.total }));
  }`;
  const { tree } = firstOf(javascriptUnits(text, { file }));
  return { file, name, start: 1, end: 6, tokens: 10, final: false, tree };
}

type Options = {
  readonly isExcepted?: (rule: string, file: string) => boolean;
  readonly search?: () => NearFinding[];
};

function findingsOf(units: readonly FactUnit[], { isExcepted, search }: Options = {}): Finding[] {
  return nearDuplicateFindings(
    units,
    {
      analyzerName: 'reuse',
      isExcepted: (rule, file = '') => isExcepted?.(rule, file) ?? false,
    },
    search === undefined ? {} : { search },
  );
}

function groupsOf(units: readonly FactUnit[], options?: Options): string[][] {
  return findingsOf(units, options).map(({ identity }) =>
    Array.from(identity.matchAll(/#(\w+)/gu), ([, name]) => String(name)),
  );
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

describe('near-duplicate over groups of copies', () => {
  it.each([
    ['three', 3],
    ['as many as are all compared with each other', FULL_BUCKET],
    ['more than are all compared with each other', 3 * FULL_BUCKET],
  ])('reports a group of %s once, naming every function', (_size, count) => {
    const names = numbered(count);
    const [finding, ...others] = findingsOf(names.map((name) => unitOf({ name })));

    expect(groupsOf(names.map((name) => unitOf({ name })))).toEqual([names]);
    expect(others).toEqual([]);
    expect(finding?.symbol).toBe(names.at(-1));
    expect(names.filter((name) => finding?.message.includes(name) !== true)).toEqual([]);
  });

  it('says for equal copies where each one is and where to call the kept one from', () => {
    const [finding] = findingsOf(['a', 'b', 'c'].map((name) => unitOf({ name })));

    expect(finding?.message).toContain(
      'c is a copy of a (src/rows.js:1) and b (src/rows.js:1) apart from renamed names.',
    );
    expect(finding?.message).toContain('Keep one, and call it from all 3 places.');
  });

  it('reports copies that differ in one value once, with the value as an example', () => {
    const units = ['a', 'b', 'c'].map((name, index) => unitOf({ name, limit: index }));
    const [finding] = findingsOf(units);

    expect(groupsOf(units)).toEqual([['a', 'b', 'c']]);
    expect(finding?.message).toContain('apart from 1 value (such as 1 / 0)');
    expect(finding?.message).toContain('call it from all 3 places');
  });

  it('counts every differing value of the group when the copies differ in different places', () => {
    const units = [
      unitOf({ name: 'a' }),
      unitOf({ name: 'b', limit: 2 }),
      unitOf({ name: 'c', table: "'orders'" }),
    ];

    expect(groupsOf(units)).toEqual([['a', 'b', 'c']]);
    expect(findingsOf(units)[0]?.message).toContain('apart from 2 values (');
  });

  it('puts an equal copy and a copy that differs in a value into one group', () => {
    const units = [
      ...['a', 'b', 'c'].map((name) => unitOf({ name })),
      unitOf({ name: 'd', limit: 2 }),
    ];

    expect(groupsOf(units)).toEqual([['a', 'b', 'c', 'd']]);
  });

  it.each([['first'], ['last']])('names all when each is only linked to the %s one', (place) => {
    const units = ['a', 'b', 'c', 'd'].map((name, index) => unitOf({ name, limit: index }));
    const links: [string, string][] =
      place === 'first'
        ? [
            ['a', 'b'],
            ['a', 'c'],
            ['a', 'd'],
          ]
        : [
            ['a', 'd'],
            ['b', 'd'],
            ['c', 'd'],
          ];

    expect(groupsOf(units, { search: () => links.map(sameFinding) })).toEqual([
      ['a', 'b', 'c', 'd'],
    ]);
  });

  it('still names each copy when the file of the first one is excepted', () => {
    const units = [
      unitOf({ name: 'a', file: 'src/legacy.js' }),
      ...['b', 'c', 'd'].map((name) => unitOf({ name })),
    ];

    expect(groupsOf(units, { isExcepted: (_rule, file) => file === 'src/legacy.js' })).toEqual([
      ['b', 'c', 'd'],
    ]);
  });

  it('still names both platform variants that are copies of a third function', () => {
    const variant = (set: string) =>
      unitOf({ name: 'read', file: `core/src/${set}Main/kotlin/net/Read.kt` });
    const units = [variant('jvm'), variant('native'), unitOf({ name: 'z', file: 'src/z.kt' })];

    expect(groupsOf(units)).toEqual([
      ['read', 'z'],
      ['read', 'z'],
    ]);
  });

  it('keeps a finding whose two functions have one name', () => {
    const units = ['a', 'b'].map((name) => unitOf({ name }));
    const search = () => [sameFinding(['a', 'b']), sameFinding(['b', 'b'])];

    expect(groupsOf(units, { search })).toEqual([
      ['a', 'b'],
      ['b', 'b'],
    ]);
  });

  it('gives the same group when the units come in another order', () => {
    const units = ['c', 'a', 'b'].map((name, index) => unitOf({ name, limit: index }));

    expect(findingsOf(units)).toEqual(findingsOf(units.toReversed()));
    expect(groupsOf(units)).toEqual([['a', 'b', 'c']]);
  });
});

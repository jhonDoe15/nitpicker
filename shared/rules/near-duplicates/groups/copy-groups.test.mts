import { describe, expect, it } from 'vitest';
import type { NearFinding } from '../../../near-duplicates/engine.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import { make } from '../../../near-duplicates/tree/nodes.mts';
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
  readonly id?: string;
  readonly total?: string;
};

const FULL_BUCKET = 16;
const KEEP = 'Keep one, and call it from all 3 places.';
const EXTRACT =
  'Extract one function that takes the differing values as parameters, and call it from all 3 places.';

function unitOf({
  name,
  file = 'src/rows.js',
  limit = 10,
  table = 'query.table',
  user = 'query.user',
  id = 'row.id',
  total = 'row.total',
}: Named): FactUnit {
  const text = `function ${name}(store, query) {
    const rows = store.select(${table}, query.filter, ${String(limit)});
    const shown = rows.filter((row) => row.visible && !row.archived);
    audit.record(query.table, shown.length, ${user});
    return shown.map((row) => ({ id: ${id}, total: ${total} }));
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

function adviceOf(finding: Finding | undefined): string {
  return String(finding?.message.split(' If this is intended')[0]);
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

    expect(adviceOf(finding)).toBe(
      'c is a copy of a (src/rows.js:1) and b (src/rows.js:1) ' +
        'apart from renamed names. ' +
        KEEP,
    );
  });

  it('reports copies that differ in one value once, with the value as an example', () => {
    const units = ['a', 'b', 'c'].map((name, index) => unitOf({ name, limit: index }));
    const [finding] = findingsOf(units);

    expect(groupsOf(units)).toEqual([['a', 'b', 'c']]);
    expect(adviceOf(finding)).toBe(
      'c is a copy of a (src/rows.js:1) and b (src/rows.js:1) ' +
        'apart from 1 value (such as 1 / 0). ' +
        EXTRACT,
    );
  });

  it('counts every differing value of the group when the copies differ in different places', () => {
    const units = [
      unitOf({ name: 'a' }),
      unitOf({ name: 'b', limit: 2 }),
      unitOf({ name: 'c', table: "'orders'" }),
    ];

    expect(groupsOf(units)).toEqual([['a', 'b', 'c']]);
    expect(adviceOf(findingsOf(units)[0])).toBe(
      'c is a copy of a (src/rows.js:1) and b (src/rows.js:1) ' +
        "apart from 2 values (such as 2 / 10 and 'orders' / the member on line 2). " +
        EXTRACT,
    );
  });

  it('starts another group for a copy that would need a fifth parameter', () => {
    const units = [
      unitOf({ name: 'a' }),
      unitOf({ name: 'b', limit: 2, table: "'orders'" }),
      unitOf({ name: 'c', user: "'nobody'", total: 'row.count' }),
      unitOf({ name: 'd', id: 'row.key' }),
    ];

    expect(groupsOf(units.slice(0, 3))).toEqual([['a', 'b', 'c']]);
    expect(groupsOf(units).filter(([first]) => first === 'a')).toEqual([
      ['a', 'b', 'c'],
      ['a', 'd'],
    ]);
  });

  it('groups copies that a solver proved equal, whose template keeps the places they differ in', () => {
    const units = ['a', 'b', 'c'].map((name) => unitOf({ name }));
    const proved = (pair: [string, string]): NearFinding => ({
      ...sameFinding(pair),
      template: make('function', [make('hole', [], { value: 'value:0' })]),
      proof: 'logic',
    });
    const search = () => [proved(['a', 'b']), proved(['a', 'c'])];
    const [finding] = findingsOf(units, { search });

    expect(groupsOf(units, { search })).toEqual([['a', 'b', 'c']]);
    expect(adviceOf(finding)).toBe(
      'c is a copy of a (src/rows.js:1) and b (src/rows.js:1) ' +
        'apart from how its logic is written (a solver proved both give the same results). ' +
        KEEP,
    );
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

  it('puts two spellings of one function into one group when equal ones are left to duplicate-clone', () => {
    const spelled = (name: string, user: string) => ({
      ...unitOf({ name, limit: 10 }),
      tree: firstOf(
        javascriptUnits(
          `function ${name}(store, ${user}) {
            const rows = store.select(${user}.table, ${user}.filter);
            const shown = rows.filter((row) => row.visible && !row.archived);
            audit.record(${user}.table, shown.length);
            return shown.map((row) => ({ id: row.id, total: row.total }));
          }`,
          { file: 'src/rows.js' },
        ),
      ).tree,
      tokens: 60,
    });
    const units = ['a', 'b', 'c', 'd'].map((name, index) =>
      spelled(name, index % 2 === 0 ? 'query' : 'request'),
    );

    expect(groupsOf(units)).toEqual([['a', 'b', 'c', 'd']]);
    expect(groupsOf(units.filter((_unit, index) => index % 2 === 0))).toEqual([]);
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

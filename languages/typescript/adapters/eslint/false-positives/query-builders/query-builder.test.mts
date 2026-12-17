import { expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

const RULE = '@typescript-eslint/no-misused-promises';

it('accepts synchronous Knex callbacks returning the supplied builder', () => {
  const callbacks = [
    'q => q.whereNull("deleted").orderBy("id")',
    'function () { return this.select("id").from("items"); }',
    '(builder) => (builder.where("active", true))',
  ];
  const source = `knex('items').modify(${callbacks[0]});
    this.knex.whereExists(${callbacks[1]});
    knex.where(${callbacks[2]});`;
  expect(
    keptNeedles(
      'src/db.ts',
      source,
      RULE,
      callbacks.map((needle) => ({ needle })),
    ),
  ).toStrictEqual([]);
});

it('keeps promises, executed queries and callbacks on unrelated APIs', () => {
  const calls = [
    'knex.where(async q => q.where("id", 1))',
    'knex.modify(q => save(q))',
    'knex.where(q => other.select("id"))',
    'knex.modify(q => q.select("id").then(save))',
    'knex.modify(q => q.where("id", 1).execute())',
    'knex.where(q => this.select("id"))',
    'items.forEach(item => item.select("id"))',
    'store.modify(row => row.select("id"))',
    'knex.modify(q => { save(q); return q.whereNull("id"); })',
    'knex.modify(identity => identity)',
  ];
  const reports = calls.map((call) => ({ needle: call.slice(call.indexOf('(') + 1, -1) }));
  expect(keptNeedles('src/db.ts', calls.join(';\n'), RULE, reports)).toHaveLength(calls.length);
});

it('keeps a separate promise report inside a query callback', () => {
  const source = 'knex.modify(q => q.whereExists(fetchRows))';
  const reports = [{ needle: 'q => q.whereExists(fetchRows)' }, { needle: 'fetchRows' }];
  expect(keptNeedles('src/db.ts', source, RULE, reports)).toStrictEqual(['fetchRows']);
});

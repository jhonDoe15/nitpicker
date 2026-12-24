import { describe, expect, it } from 'vitest';
import { sqlSchema } from './sql-statements.mts';

function changesOf(sql: string) {
  return (sqlSchema(sql).changes ?? []).map(({ kind, table, name, to }) => ({
    kind,
    table,
    name,
    to,
  }));
}

describe('sqlSchema changes', () => {
  it.each([
    [
      'drop column',
      'ALTER TABLE orders DROP COLUMN note;',
      { kind: 'drop-column', table: 'orders', name: 'note', to: undefined },
    ],
    [
      'drop constraint',
      'ALTER TABLE orders DROP CONSTRAINT fk_owner;',
      { kind: 'drop-constraint', table: 'orders', name: 'fk_owner', to: undefined },
    ],
    [
      'rename table',
      'ALTER TABLE orders RENAME TO purchases;',
      { kind: 'rename-table', table: 'orders', name: undefined, to: 'purchases' },
    ],
    [
      'rename column',
      'ALTER TABLE orders RENAME COLUMN note TO memo;',
      { kind: 'rename-column', table: 'orders', name: 'note', to: 'memo' },
    ],
    [
      'rename constraint',
      'ALTER TABLE orders RENAME CONSTRAINT fk_owner TO fk_user;',
      { kind: 'rename-constraint', table: 'orders', name: 'fk_owner', to: 'fk_user' },
    ],
  ])('reads %s', (_name, sql, change) => {
    expect(changesOf(sql)).toEqual([change]);
  });

  it('reads every table of a drop table statement', () => {
    expect(changesOf('DROP TABLE IF EXISTS a, b;').map(({ table }) => table)).toEqual(['a', 'b']);
  });

  it.each([
    ['a drop with nothing named', 'ALTER TABLE orders DROP'],
    ['a rename without a target', 'ALTER TABLE orders RENAME COLUMN note'],
    ['a rename column that names nothing', 'ALTER TABLE orders RENAME COLUMN'],
    [
      'an alteration that is not a drop or a rename',
      'ALTER TABLE orders ALTER COLUMN note TYPE text',
    ],
    ['an alteration without actions', 'ALTER TABLE orders ;'],
  ])('reads no change from %s', (_name, sql) => {
    expect(changesOf(sql)).toEqual([]);
  });

  it('leaves out the changes inside a dollar-quoted body', () => {
    const sql = 'DO $$ BEGIN ALTER TABLE a DROP COLUMN b; END $$;\nALTER TABLE c DROP COLUMN d;';

    expect(changesOf(sql).map(({ table }) => table)).toEqual(['c']);
  });
});

describe('sqlSchema definitions', () => {
  it.each([
    [
      'an index on an access method',
      'CREATE INDEX ON a USING btree (b);',
      [{ table: 'a', columns: ['b'] }],
    ],
    ['an index on a table without columns', 'CREATE INDEX i ON a;', [{ table: 'a', columns: [] }]],
    [
      'an index on an expression',
      'CREATE INDEX ON a (lower(b), c);',
      [{ table: 'a', columns: [undefined, 'c'] }],
    ],
    ['a key without columns', 'CREATE TABLE a (PRIMARY KEY);', [{ table: 'a', columns: [] }]],
    ['a constraint with nothing after its name', 'CREATE TABLE a (CONSTRAINT c);', []],
    ['a table made from a query', 'CREATE TABLE a AS SELECT 1;', []],
    ['an index statement without a table', 'CREATE INDEX i;', []],
    ['a statement that creates neither', 'CREATE VIEW v AS SELECT 1;', []],
    ['an alteration of something else', 'ALTER VIEW v RENAME TO w;', []],
  ])('reads %s', (_name, sql, indexes) => {
    expect(sqlSchema(sql).indexes).toEqual(indexes);
  });
});

describe('sqlSchema quoted punctuation', () => {
  it.each([
    ['a semicolon', 'ALTER TABLE t ADD COLUMN ";" int, ADD COLUMN b int REFERENCES c(id);'],
    ['a comma', 'ALTER TABLE t ADD COLUMN "," int, ADD COLUMN b int REFERENCES c(id);'],
    ['a parenthesis', 'ALTER TABLE t ADD COLUMN "(" int, ADD COLUMN b int REFERENCES c(id);'],
    ['a parenthesis in a definition', 'CREATE TABLE t (")" int, b int REFERENCES c(id));'],
  ])('reads past a column quoted as %s', (_name, sql) => {
    expect(sqlSchema(sql).foreignKeys.map(({ table, columns }) => ({ table, columns }))).toEqual([
      { table: 't', columns: ['b'] },
    ]);
  });
});

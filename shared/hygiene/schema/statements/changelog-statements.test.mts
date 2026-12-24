import { describe, expect, it } from 'vitest';
import { xmlSchema, yamlSchema } from './changelog-statements.mts';

const EMPTY = { foreignKeys: [], indexes: [] };

function changeSet(changes: readonly unknown[], extra: Record<string, unknown> = {}): unknown {
  return { databaseChangeLog: [{ changeSet: { ...extra, changes } }] };
}

function yamlFacts(document: unknown, text = '') {
  return yamlSchema(text, () => [document]);
}

describe('xmlSchema', () => {
  it('ignores constraints that belong to no table or no column', () => {
    const text = [
      '<constraints primaryKey="true" references="a(id)"/>',
      '<createTable tableName="orders"><constraints unique="true"/></createTable>',
    ].join('\n');

    expect(xmlSchema(text)).toEqual(EMPTY);
  });

  it.each([
    ['a negation of another database', '!mysql', 1],
    ['a negation of PostgreSQL', '!postgresql', 0],
    ['all databases', 'all', 1],
  ])('reads a change set for %s', (_name, dbms, count) => {
    const text = `<changeSet dbms="${dbms}"><addPrimaryKey tableName="a" columnNames="id"/></changeSet>`;

    expect(xmlSchema(text).indexes).toHaveLength(count);
  });
});

describe('yamlSchema columns', () => {
  const table = (constraints: unknown) =>
    changeSet([
      {
        createTable: {
          tableName: 'Orders',
          columns: [{ column: { name: 'Owner_Id', constraints } }],
        },
      },
    ]);

  it.each([
    ['a primary key', { primaryKey: true }],
    ['a unique column', { unique: true }],
  ])('counts %s as an index', (_name, constraints) => {
    expect(yamlFacts(table(constraints))).toEqual({
      foreignKeys: [],
      indexes: [{ table: 'orders', columns: ['owner_id'] }],
    });
  });

  it.each([
    ['references', { references: 'owners(id)' }],
    ['a referenced table', { referencedTableName: 'owners' }],
    ['a foreign key name', { foreignKeyName: 'fk_owner' }],
  ])('reads a foreign key from %s, at the column in the text', (_name, constraints) => {
    const text = 'column:\n  name: Owner_Id\n';

    expect(yamlFacts(table(constraints), text).foreignKeys).toEqual([
      { table: 'orders', columns: ['owner_id'], at: text.indexOf('Owner_Id') },
    ]);
  });

  it('reads no fact from a column without constraints or a column without a name', () => {
    const document = changeSet([
      { addColumn: { tableName: 'a', columns: [{ column: { name: 'b' } }, { column: {} }] } },
    ]);

    expect(yamlFacts(document)).toEqual(EMPTY);
  });
});

describe('yamlSchema keys and statements', () => {
  it('reads changes that leave out their table, columns or SQL', () => {
    const document = changeSet([
      { addForeignKeyConstraint: {} },
      { addUniqueConstraint: {} },
      { createIndex: {} },
      { sql: {} },
    ]);

    expect(yamlFacts(document)).toEqual({
      foreignKeys: [{ table: undefined, columns: [], at: 0 }],
      indexes: [
        { table: undefined, columns: [] },
        { table: undefined, columns: [] },
      ],
    });
  });

  it('places repeated column names at successive positions, and a missing one at the last', () => {
    const key = (baseColumnNames: string) => ({
      addForeignKeyConstraint: { baseTableName: 'a', baseColumnNames },
    });
    const document = changeSet([key('owner_id'), key('owner_id'), key('shop_id')]);

    expect(yamlFacts(document, 'owner_id owner_id').foreignKeys.map(({ at }) => at)).toEqual([
      0, 9, 10,
    ]);
  });

  it('reads nothing from scalars or without a YAML parser', () => {
    expect(yamlFacts('none')).toEqual(EMPTY);
    expect(yamlSchema('databaseChangeLog: []')).toEqual(EMPTY);
  });
});

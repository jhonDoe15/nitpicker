import { describe, expect, it } from 'vitest';
import type { ColumnDeclaration, Fact } from '../fact-types.mts';
import { alembicColumns, xmlColumns } from './changelog-columns.mts';
import { drizzleColumnFacts } from './drizzle-columns.mts';
import { prismaColumnFacts } from './prisma-columns.mts';
import { sqlColumnDeclarations } from './sql-columns.mts';

function declared(columns: readonly ColumnDeclaration[]): unknown[] {
  return columns.map(({ table, column, width, line }) => [table, column, width, line]);
}

function facts(found: readonly Fact[]): unknown[] {
  return found.map(({ label, width, line, entities }) => [label, width, line, entities]);
}

describe('column widths of Liquibase XML changelogs', () => {
  it('reads created, added and retyped columns that name a table and a column', () => {
    const columns = xmlColumns(
      'changes.xml',
      [
        '<createTable tableName="app.owners">',
        '  <column name="city" type="VARCHAR(40)"/>',
        '  <column name="id" type="int"/>',
        '  <column name="bare"/>',
        '  <column type="VARCHAR(3)"/>',
        '</createTable>',
        '<addColumn><column name="lost" type="VARCHAR(3)"/></addColumn>',
        '<modifyDataType tableName="owners" columnName="city" newDataType="nvarchar(60)"/>',
        '<modifyDataType tableName="owners" columnName="id"/>',
        '<modifyDataType tableName="owners" newDataType="char(2)"/>',
      ].join('\n'),
    );

    expect(declared(columns)).toStrictEqual([
      ['owners', 'city', 40, 2],
      ['owners', 'id', undefined, 3],
      ['owners', 'bare', undefined, 4],
      ['owners', 'city', 60, 8],
      ['owners', 'id', undefined, 9],
    ]);
  });
});

describe('column widths of Alembic migrations', () => {
  it('reads new columns and type changes, and ignores other alterations', () => {
    const columns = alembicColumns(
      'versions/1.py',
      [
        "op.create_table('owners', sa.Column('city', sa.String(length=40)), sa.Column('id', sa.Integer))",
        "op.alter_column('owners', 'city', type_=sa.String(60))",
        "op.alter_column('owners', 'city', nullable=False)",
        "op.alter_column('owners', column_name='city', type_=sa.String(9))",
      ].join('\n'),
    );

    expect(declared(columns)).toStrictEqual([
      ['owners', 'city', 40, 1],
      ['owners', 'city', 60, 2],
    ]);
  });
});

describe('column widths of SQL, Drizzle and Prisma sources', () => {
  it('declares nothing for a SQL file that cannot be read', () => {
    expect(sqlColumnDeclarations(['gone.sql'], () => undefined)).toEqual([]);
  });

  it('labels a Drizzle table that is not assigned by its database name', () => {
    const found = drizzleColumnFacts(
      'schema.ts',
      "export default [pgTable('owners', {\n  city: varchar('town', { length: 40 }),\n})];\n",
    );

    expect(facts(found)).toStrictEqual([['owners.city', 40, 2, ['owner']]]);
  });

  it('reads a Prisma model whose closing brace is missing', () => {
    const found = prismaColumnFacts(
      'schema.prisma',
      'model Owner {\n  city String @db.VarChar(40)',
    );

    expect(facts(found)).toStrictEqual([['Owner.city', 40, 2, ['owner']]]);
  });
});

describe('column widths of MySQL modifications', () => {
  it('reads the width of a modified column', () => {
    const columns = sqlColumnDeclarations(
      ['V2__modify.sql'],
      () => 'ALTER TABLE owners MODIFY COLUMN city VARCHAR(70);',
    );

    expect(declared(columns)).toStrictEqual([['owners', 'city', 70, 1]]);
  });
});

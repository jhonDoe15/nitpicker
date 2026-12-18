import { describe, expect, it } from 'vitest';
import type { ForeignKeyFact, MigrationSchema, SchemaChange } from '../schema-types.mts';
import { laterChanges, migrationOrder } from './later-changes.mts';

const KEY: ForeignKeyFact = { table: 'orders', columns: ['owner_id'], name: 'fk_owner', at: 10 };

const NAMED = { table: 'orders', columns: ['owner_id'], name: 'fk_owner' };

function migration(file: string, changes?: SchemaChange[]): MigrationSchema {
  const schema =
    changes === undefined
      ? { foreignKeys: [], indexes: [] }
      : { foreignKeys: [], indexes: [], changes };
  return { file, text: '', declared: true, schema };
}

function change(kind: SchemaChange['kind'], extra: Partial<SchemaChange> = {}): SchemaChange {
  return { kind, table: 'orders', at: 20, ...extra };
}

function followed(changes: SchemaChange[]) {
  const ordered = [migration('db/V1.sql'), migration('db/V2.sql', changes)];
  return laterChanges(ordered)(0, KEY);
}

describe('laterChanges', () => {
  it.each([
    ['dropped with its table', change('drop-table')],
    ['dropped with its column', change('drop-column', { name: 'owner_id' })],
    ['dropped by name', change('drop-constraint', { name: 'fk_owner' })],
  ])('has no key left once the foreign key is %s', (_name, later) => {
    expect(followed([later])).toBeUndefined();
  });

  it.each([
    ['another column dropped', change('drop-column', { name: 'note' })],
    ['another constraint dropped', change('drop-constraint', { name: 'fk_other' })],
    ['another constraint renamed', change('rename-constraint', { name: 'fk_other', to: 'x' })],
    ['another column renamed', change('rename-column', { name: 'note', to: 'memo' })],
    ['another table changed', change('drop-table', { table: 'items' })],
  ])('keeps the key when %s', (_name, later) => {
    expect(followed([later])).toEqual([NAMED, NAMED]);
  });

  it('follows renames of the table, the column and the constraint', () => {
    const names = followed([
      change('rename-table', { to: 'purchases' }),
      change('rename-column', { table: 'purchases', name: 'owner_id', to: 'user_id' }),
      change('rename-constraint', { table: 'purchases', name: 'fk_owner', to: 'fk_user' }),
    ]);

    expect(names?.at(-1)).toEqual({ table: 'purchases', columns: ['user_id'], name: 'fk_user' });
    expect(names).toHaveLength(4);
  });

  it('reads a migration without recorded changes, and an index with no migration', () => {
    const lookup = laterChanges([migration('db/V1.sql')]);

    expect(lookup(0, KEY)).toEqual([NAMED]);
    expect(lookup(3, KEY)).toEqual([NAMED]);
  });

  it('looks only at later changes of the same migration set', () => {
    const ordered = [
      migration('db/a/V1.sql', [change('drop-table', { at: 5 })]),
      migration('db/b/V2.sql', [change('drop-table')]),
    ];

    expect(laterChanges(ordered)(0, KEY)).toEqual([NAMED]);
  });
});

describe('migrationOrder', () => {
  it('sorts the files by their numbers, not their letters', () => {
    expect(
      migrationOrder([migration('V10.sql'), migration('V2.sql')]).map(({ file }) => file),
    ).toEqual(['V2.sql', 'V10.sql']);
  });
});

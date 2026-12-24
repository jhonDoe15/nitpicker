import { describe, expect, it } from 'vitest';
import { alembicSchema } from './alembic-statements.mts';

const EMPTY = { foreignKeys: [], indexes: [] };

describe('alembicSchema', () => {
  it.each([
    ['a closing bracket that opens nothing', ') op.create_index("i", "a", ["b"])'],
    ['an index call that never closes', 'op.create_index("i", "a", ["b"]'],
  ])('reads the index past %s', (_name, source) => {
    expect(alembicSchema(source).indexes).toEqual([{ table: 'a', columns: ['b'] }]);
  });

  it('reads an index without columns', () => {
    expect(alembicSchema('op.create_index("i", "a")').indexes).toEqual([
      { table: 'a', columns: [] },
    ]);
  });

  it.each([
    ['a column without a name', 'op.create_table("a", sa.Column(sa.Integer(), index=True))'],
    ['a table part that calls nothing', 'op.create_table("a", columns)'],
    ['a table part that is only parentheses', 'op.create_table("a", ("b"))'],
    ['an operation name that is missing', 'op("a")'],
    ['an operation that changes no key', 'op.drop_table("a")'],
  ])('reads no fact from %s', (_name, source) => {
    expect(alembicSchema(source)).toEqual(EMPTY);
  });

  it('takes the table of a batch for its index and foreign key operations', () => {
    const source = [
      'with op.batch_alter_table("lines") as batch_op:',
      '    batch_op.create_index("i", ["order_id"])',
      '    batch_op.create_foreign_key("f", "orders", ["order_id"], ["id"])',
    ].join('\n');

    expect(alembicSchema(source)).toEqual({
      foreignKeys: [
        { table: 'lines', columns: ['order_id'], at: source.indexOf('batch_op.create_f') },
      ],
      indexes: [{ table: 'lines', columns: ['order_id'] }],
    });
  });
});

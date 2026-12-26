export const GENERIC_FORM =
  'a batch method (`findByIds`, `findAllById`, `createMany`, `insertMany`) or `WHERE id IN (...)`';
export const PRISMA_FORM =
  '`findMany({ where: { id: { in: ids } } })`, or `createMany` and `updateMany` for writes';
export const KNEX_FORM = '`whereIn(column, ids)`, or `insert(rows)` with an array of rows';
export const TYPEORM_FORM =
  'a set condition such as `findBy({ id: In(ids) })`, or `insert(rows)` for several rows';

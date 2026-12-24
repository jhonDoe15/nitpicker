import { Kysely } from 'kysely';
const STATUSES = ['a', 'b'];
export const reported = (db, rows) => db.insertInto('a').values(Array.from(rows)).execute();
export const mapped = (db, rows) => db.insertInto('a').values(Array.from(rows).map((row) => row.a)).execute();
export async function checked(db, ids) {
  if (ids.length === 0) {
    return;
  }
  await db
    .deleteFrom('a')
    .where('id', 'in', Array.from(new Set(ids)))
    .execute();
}
export const fixed = (db) => db.deleteFrom('a').where('s', 'in', Array.from(STATUSES)).execute();
export const sized = (db) =>
  db
    .insertInto('a')
    .values(Array.from({ length: 3 }, () => ({ b: 1 })))
    .execute();

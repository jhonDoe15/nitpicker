import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
const part = async (list, db) =>
  db
    .select()
    .from(users)
    .where(inArray(users.id, list.map(idOf)));
export async function f1(db, ids, more) {
  for (let at = 0; at < ids.length; at += 9) await part(ids.slice(at, at + 9), db);
}

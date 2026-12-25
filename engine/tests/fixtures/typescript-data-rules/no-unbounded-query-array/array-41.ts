import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
const parts = { part: (db, list) => db.select().from(users).where(inArray(users.id, list)) };
export async function f1(db, ids, more) {
  await parts.part(db, ids.slice(0, 9));
}

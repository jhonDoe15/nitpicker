import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
async function part(db, { list }) {
  return db.select().from(users).where(inArray(users.id, list));
}
export async function f1(db, ids, more) {
  await part(db, { list: ids.slice(0, 9) });
}

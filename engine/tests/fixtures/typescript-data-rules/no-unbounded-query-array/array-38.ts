import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
export async function part(db, list) {
  return db.select().from(users).where(inArray(users.id, list));
}
export async function f1(db, ids, more) {
  await part(db, ids.slice(0, 9));
}

import { inArray } from 'drizzle-orm';
import { chunk } from 'lodash';
export const part = (db, list) => db.select().from(users).where(inArray(users.id, list));
export async function f1(db, ids, more) {
  await part(db, ids.slice(0, 9));
}

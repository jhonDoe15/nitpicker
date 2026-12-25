import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Ids = z.array(z.string()).max(9).transform(grow);
export async function f1(db, users, body) {
  const ids = Ids.parse(body);
  return db.select().from(users).where(inArray(users.id, ids));
}

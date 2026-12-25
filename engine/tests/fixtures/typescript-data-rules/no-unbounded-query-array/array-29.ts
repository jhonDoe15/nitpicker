import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Ids = other.array().max(9);
export async function f1(db, users, body) {
  const ids = Ids.parse(body);
  return db.select().from(users).where(inArray(users.id, ids));
}

import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Body = z.object({});
export async function f1(db, users, body) {
  const {
    a: { ids },
  } = Body.parse(body);
  return db.select().from(users).where(inArray(users.id, ids));
}

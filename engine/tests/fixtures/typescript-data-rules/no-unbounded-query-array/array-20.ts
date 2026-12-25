import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Ids = z.string().array().nonempty().max(9);
export async function f1(db, users, body) {
  return db
    .select()
    .from(users)
    .where(inArray(users.id, Ids.parse(body)));
}

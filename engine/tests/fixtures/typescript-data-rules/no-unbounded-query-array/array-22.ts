import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Base = z.object({ ids: z.array(z.string()).max(9) });
const Body = Base.extend({ on: z.boolean() });
export async function f1(db, users, body) {
  const input = Body.parse(body);
  return db.select().from(users).where(inArray(users.id, input.ids));
}

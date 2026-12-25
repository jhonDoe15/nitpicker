import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Base = z.object({ ids: z.array(z.string()).max(9) });
const Body = Base.extend({ ids: z.array(z.string()) });
export async function f1(db, users, body) {
  const { ids } = Body.parse(body);
  return db.select().from(users).where(inArray(users.id, ids));
}

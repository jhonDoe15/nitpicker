import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Ids = z.array(z.string()).max(9);
const Body = z.object({ list: z.object({ ids: Ids.optional() }) });
export async function f1(db, users, body) {
  const {
    list: { ids = [] },
  } = await Body.parseAsync(body);
  return db.select().from(users).where(inArray(users.id, ids));
}

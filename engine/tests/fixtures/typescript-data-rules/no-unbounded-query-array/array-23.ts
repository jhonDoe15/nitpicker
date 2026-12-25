import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
const Body = z.object({ ids: z.array(z.string()).max(9) }).strict();
export async function f1(db, users, body) {
  const result = Body.safeParse(body);
  if (!result.success) return;
  return db.select().from(users).where(inArray(users.id, result.data.ids));
}

import { inArray } from 'drizzle-orm';
import * as z from 'zod/v4';
export async function f1(db, users, body) {
  const ids = load().parse(body);
  return db.select().from(users).where(inArray(users.id, ids));
}
export async function f2(db, users, body) {
  const ids = load()[body](body);
  return db.select().from(users).where(inArray(users.id, ids));
}

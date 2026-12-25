import { ROLES } from './roles.ts';
import { eq, inArray } from 'drizzle-orm';
import { db, orders, users } from './db.ts';
export async function f1(id, n) {
  return db.select().from(users).where(inArray(users.id, ROLES));
}

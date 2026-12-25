import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function load(id: string, userId: string) {
  const rows = await db.select().from(sessions).where(and(eq(sessions.id, id), eq(sessions.userId, userId))).limit(1);
  return rows[0];
}

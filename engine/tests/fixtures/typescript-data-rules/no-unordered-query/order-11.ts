import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function sessionOf(userId: string) {
  const rows = await db.select().from(sessions).where(eq(sessions.userId, userId)).limit(1);
  return rows.length === 0 ? undefined : rows[0].data;
}

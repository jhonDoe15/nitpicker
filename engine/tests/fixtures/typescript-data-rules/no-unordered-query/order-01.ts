import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function hasMoreThan(userId: string, n: number) {
  const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.userId, userId)).limit(n + 1);
  return rows.length > n;
}

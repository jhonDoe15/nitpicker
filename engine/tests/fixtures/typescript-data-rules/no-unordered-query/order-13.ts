import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function list(userId: string, size: number) {
  const rows = await db.select().from(sessions).where(eq(sessions.userId, userId)).limit(size + 1);
  return { rows: rows.slice(0, size), more: rows.length > size };
}

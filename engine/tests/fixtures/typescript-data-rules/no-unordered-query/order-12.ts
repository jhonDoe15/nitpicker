import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function load(id: string) {
  const rows = await db.select().from(sessions).where(or(eq(sessions.id, id), eq(sessions.parentId, id))).limit(1);
  return rows[0];
}

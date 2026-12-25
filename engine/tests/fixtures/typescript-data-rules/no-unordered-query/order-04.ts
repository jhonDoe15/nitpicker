import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function load(id: string) {
  const [session] = await db.select().from(sessions).where(eq(sessions.id, id)).limit(1);
  return session;
}

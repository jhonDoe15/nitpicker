import { and, eq, or } from 'drizzle-orm';
import { db, sessions } from './db.ts';
export async function removeUnused(agentId: string) {
  const remaining = await db.select().from(sessions).where(eq(sessions.agentId, agentId)).limit(1);
  if (remaining.length === 0) await remove(agentId);
}

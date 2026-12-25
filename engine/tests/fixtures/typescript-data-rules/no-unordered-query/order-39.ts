import { eq, inArray, isNull } from 'drizzle-orm';
import { db, jobs } from './db.ts';
export async function f1(kind, n, values) { const rows = await db.select().from(jobs).where(isNull(jobs.seenAt) || values).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f2(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set({ [n]: 1 }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f3(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set().where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f4(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set({ ["seen"]: 1 }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f5(kind, n, values) { const rows = await db.select().from(jobs).limit(100); await db.delete(jobs).where(inArray(jobs.id, rows.map((row) => row.id))); return n ? rows : []; }

import { and, eq, inArray, or } from 'drizzle-orm';
import { db, sessions, users } from './db.ts';
export async function f1(id, n) { const row = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => rows[0] ?? null); if (row) return; }
export async function f2(id, n) { const row = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => { return rows[0]; }); return !row; }
export async function f3(id, n) { const [row] = n ? await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1) : []; return !!row; }
export async function f4(id, n) { const [row] = await (n ? db.select().from(sessions).where(eq(sessions.userId, id)).limit(1) : []); return row !== undefined; }
export async function f5(id, n) { const rows = (await db.select().from(sessions).where(eq(sessions.userId, id)).limit(n)) ?? []; return rows.length; }
export async function f6(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); const row = rows[0] || null; return !!row; }
export async function f7(id, n) { const [a, b] = await Promise.all([db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => rows[0] ?? null), n]); return Boolean(a) && b; }
export async function f8(id, n) { const row = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => rows[0] ?? null); return row; }
export async function f9(id, n) { return db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => rows[0]).then((row) => !row); }
export async function f10(id, n) { const [row] = n ? await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1) : []; return row; }
export async function f11(id, n) { const read = async () => { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return rows; }; read(); }
export async function f12(id, n) { const row = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).finally((rows) => rows); return row[0]; }
export async function f13(id, n) { const row = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then(use, (rows) => rows[0]); return !row; }
export async function f14(id, n) { const where = and(eq(sessions.id, id), eq(sessions.userId, n)); return db.select().from(sessions).where(and(where, eq(sessions.on, true))).limit(1); }
export async function f15(id, n) { const parts = [eq(sessions.id, id)]; if (n) parts.push(eq(sessions.on, true)); return db.select().from(sessions).where(and(...parts)).limit(1); }
export async function f16(id, n) { const table = sessions; return db.select().from(table).where(eq((table as any).id, id)).limit(1); }
export async function f17(id, n) { const where = eq(sessions.userId, id); return db.select().from(sessions).where(where).limit(1); }
export async function f18(id, n) { const parts = [eq(sessions.id, id)]; return db.select().from(sessions).where(or(...parts, n)).limit(1); }
export async function f19(id, n) { const parts = [and(...parts)]; return db.select().from(sessions).where(and(...parts)).limit(1); }
export async function f20(id, n) { let where = eq(sessions.id, id); if (n) where = undefined; return db.select().from(sessions).where(where).limit(1); }

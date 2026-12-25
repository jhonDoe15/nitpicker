import { and, eq, inArray, not, notInArray } from 'drizzle-orm';
import { db, messages, sessions, users } from './db.ts';
export async function f1(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return row === undefined; }
export async function f2(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); if (!row) throw new Error('none'); }
export async function f3(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return Boolean(row) && n > 1; }
export async function f4(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return rows[0] != null; }
export async function f5(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return rows.at(0) !== undefined; }
export async function f6(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(n + 1); const last = rows[n]; return !!last; }
export async function f7(id, n) { const { length } = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(n); return length; }
export async function f8(id, n) { return (await db.select().from(sessions).where(eq(sessions.userId, id)).limit(n)).length; }
export async function f9(id, n) { return db.select().from(sessions).where(eq(sessions.userId, id)).limit(n).then((rows) => rows.length); }
export async function f10(id, n) { const rows = db.select().from(sessions).where(eq(sessions.userId, id)).limit(n).all(); return rows.length > 2; }
export async function f11(id, n) { const [rows, [first]] = await Promise.all([db.select().from(sessions).where(eq(sessions.userId, id)).limit(n), db.select().from(sessions).where(eq(sessions.userId, id)).limit(1)]); return rows.length > 2 || first !== undefined; }
export async function f12(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return row; }
export async function f13(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return row ?? undefined; }
export async function f14(id, n) { const [row] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return row === n; }
export async function f15(id, n) { const [row = {}] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return row === undefined; }
export async function f16(id, n) { const [, ...rest] = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return rest.length; }
export async function f17(id, n) { let rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); rows = [...rows, n]; return rows.length; }
export async function f18(id, n) { const { length, 0: row } = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return length > 0 && row; }
export async function f19(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); }
export async function f20(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return rows.filter((row) => row.on).length; }
export async function f21(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); rows.length = 0; return rows.length; }
export async function f22(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).limit(1); return n && rows; }
export async function f23(id, n) { return db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then((rows) => rows[0]); }
export async function f24(id, n) { return db.select().from(sessions).where(eq(sessions.userId, id)).limit(1).then(first); }
export async function f25(id, n) { const [rows] = await Promise.all([db.select().from(sessions).where(eq(sessions.userId, id)).limit(1)]); return rows[0]; }
export async function f26(id, n) { const [rows] = await Promise.race([db.select().from(sessions).where(eq(sessions.userId, id)).limit(1)]); return rows.length; }
export async function f27(id, n) { const rows = await db.select().from(sessions).where(eq(sessions.userId, id)).offset(n).limit(1); return rows.length > 0; }
export async function f28(id, n) { return db.select().from(sessions).where(eq(id, sessions.id)).limit(1); }
export async function f29(id, n) { return db.select().from(sessions).innerJoin(users, eq(sessions.userId, users.id)).where(eq(sessions.id, id)).limit(1); }
export async function f30(id, n) { return db.select().from(sessions).where(not(eq(sessions.id, id))).limit(1); }
export async function f31(id, n) { return db.select().from(sessions).where(eq(sessions.id, sessions.parentId)).limit(1); }
export async function f32(id, n) { return db.select().from(sessions).innerJoin(messages, eq(messages.sessionId, sessions.id)).where(eq(sessions.id, id)).limit(1); }
export async function f33(id, n) { return db.select().from(sessions).innerJoin(users, eq(sessions.userId, users.id)).where(eq(users.id, id)).limit(1); }
export async function f34(id, n) { return db.select().from(sessions).where(n ? eq(sessions.id, id) : undefined).limit(1); }
export async function f35(id, n) { return db.select().from(sessions).where(eq(sessions.id, id)).limit(2); }
export async function f36(id, n) { const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500); await db.delete(sessions).where(inArray(sessions.id, rows.map((row) => row.id))); return rows.length; }
export async function f37(id, n) { const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500); await db.update(sessions).set({ state: "gone" }).where(inArray(sessions.id, rows.map(({ id }) => id))); }
export async function f38(id, n) { await db.delete(sessions).where(inArray(sessions.id, db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500))); }
export async function f39(id, n) { const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500); await db.delete(sessions).where(notInArray(sessions.id, rows.map((row) => row.id))); }
export async function f40(id, n) { const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500); await db.delete(messages).where(inArray(messages.id, rows.map((row) => row.id))); }
export async function f41(id, n) { const [row] = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500); await db.delete(sessions).where(eq(sessions.id, row.id)); return row; }

import { eq, inArray } from 'drizzle-orm';
import { db, jobs } from './db.ts';
export async function f1(id, n) { const [row] = await db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return row && n; }
export async function f2(id, n) { const [row] = await db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return (n || row) && true; }
export async function f3(id, n) { const [, rows] = await Promise.all([n, db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return rows.length; }
export async function f4(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); if (a.status === 'rejected') throw a.reason; return Boolean(a.value[0]); }
export async function f5(id, n) { const [, a] = await Promise.allSettled([n, db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1)]); if (a.status === 'rejected') throw n; if (a.value.length > n) throw id; return a.value; }
export async function f6(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); const rows = a.status === 'fulfilled' ? a.value : []; return rows.length; }
export async function f7(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(5); for (const { id } of rows) await db.delete(jobs).where(eq(jobs.id, id)); }
export async function f8(id, n) { const all = await Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return all.length; }
export async function f9(id, n) { const [a] = await Promise.all([n, db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return a.length; }
export async function f10(id, n) { const [, a] = await Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(5), n]); return a.length; }
export async function f11(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return a.value; }
export async function f12(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return a.value[0]; }
export async function f13(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return a; }
export async function f14(id, n) { const [a] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return a.toString(); }
export async function f15(id, n) { const [{ value }] = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return value; }
export async function f16(id, n) { const all = await Promise.allSettled([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)]); return all.length; }
export async function f17(id, n) { return (await Promise.race([db.select().from(jobs).where(eq(jobs.on, true)).limit(5)])).length; }
export async function f18(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(5); return ids(rows.slice(0, 2)); }
export async function f19(id, n) { let row; const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(5); for (row of rows) await db.delete(jobs).where(eq(jobs.id, row.id)); }
export async function f20(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(5); await db.delete(jobs).where(inArray(jobs.id, rows.slice(0, 2))); }
export async function f21(id, n) { const rows = await db.select().from(sql`jobs`).limit(5); await use(rows); }
export async function f22(id, n) { return db.select().from(jobs).innerJoin(open(), eq(jobs.id, id)).where(eq(jobs.id, id)).limit(5); }
export async function f23(id, n) { return db.select().from(jobs).innerJoin(open(), eq(jobs.id, id)).where(eq(jobs.id, id)).limit(1); }

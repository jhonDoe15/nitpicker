import { and, eq, inArray, isNull, sql } from 'drizzle-orm';
import { db, jobs, activeOnly } from './db.ts';
export async function f1(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set({ kind: "done" }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f2(kind, n, values) { const rows = await db.select().from(jobs).where(sql`seen_at is null`).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f3(kind, n, values) { const rows = await db.select().from(jobs).where(and(n ? eq(jobs.kind, kind) : undefined, isNull(jobs.seenAt))).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f4(kind, n, values) { const where = [isNull(jobs.seenAt)]; const rows = await db.select().from(jobs).where(and(...where)).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f5(kind, n, values) { const rows = await db.select().from(jobs).where(n && isNull(jobs.seenAt)).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f6(kind, n, values) { const rows = await db.select().from(jobs).where(values).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f7(kind, n, values) { const rows = await db.select().from(jobs).where(activeOnly(jobs)).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f8(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set(values).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f9(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set({ ...values }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f10(kind, n, values) { const rows = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f11(kind, n, values) { const rows = await db.select().from(jobs).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f12(kind, n, values) { const where = eq(jobs.kind, kind); const rows = await db.select().from(jobs).where(and(where, null)).limit(100); await db.update(jobs).set({ seenAt: n }).where(inArray(jobs.id, rows.map((row) => row.id))); }
export async function f13(kind, n, values) { const [row] = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(1); await db.update(jobs).set({ kind: "done" }).where(eq(jobs.id, row.id)); log(row.name); }
export async function f14(kind, n, values) { for (const kind of values) { const [row] = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(1); await db.delete(jobs).where(eq(jobs.id, row.id)); } }
export async function f15(kind, n, values) { const rows = await db.select().from(jobs).limit(100); expect(rows).toHaveLength(1); }
export async function f16(kind, n, values) { const ok = await exportRows(db.select().from(jobs).limit(100)); if (!ok) throw new Error("no"); }
export async function f17(kind, n, values) { const ok = await runExport(db.select().from(jobs).limit(100)); return !!ok; }
export async function f18(kind, n, values) { const rows = await db.select().from(jobs).limit(100); expect(rows).toEqual([n]); }
export async function f19(kind, n, values) { const rows = await db.select().from(jobs).limit(100); check(rows).toHaveLength(1); }

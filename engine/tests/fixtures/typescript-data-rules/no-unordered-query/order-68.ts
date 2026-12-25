import { count, eq, max, sql } from 'drizzle-orm';
import { db, jobs } from './db.ts';
export async function f1(id, n) { const [row] = await db.select({ top: sql<number>`COALESCE(MAX(${jobs.version}), 0)` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f2(id, n) { const [row] = await db.select({ top: sql`SUM (${jobs.size})`, low: sql`MIN(${jobs.size})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f3(id, n) { const [row] = await db.select({ top: max(jobs.version) }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f4(id, n) { const [row] = await db.select({ top: count() }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f5(id, n) { const [row] = await db.select({ top: sql`1` }).from(jobs).where(eq(jobs.team, id)).groupBy(jobs.kind).limit(1); return row; }
export async function f6(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version})`, id: jobs.id }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f7(id, n) { const [row] = await db.select({ top: sql`COUNT(*)` }).from(jobs).where(eq(jobs.team, id)).groupBy(jobs.kind).limit(1); return row; }
export async function f8(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version}) OVER (PARTITION BY ${jobs.kind})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f9(id, n) { const [row] = await db.select({ top: sql`(SELECT MAX(version) FROM runs WHERE runs.job = ${jobs.id})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f10(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version}) OVER recent` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f11(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version}) Over (Partition By ${jobs.kind})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f12(id, n) { const [row] = await db.select({ top: sql`(Select MAX(version) FROM runs WHERE runs.job = ${jobs.id})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }
export async function f13(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version})` }).from(jobs).where(eq(jobs.team, id)).union(n).limit(1); return row; }
export async function f14(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version})` }).from(jobs).where(eq(jobs.team, id)).unionAll(n).limit(1); return row; }
export async function f15(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version})` }).from(jobs).where(eq(jobs.team, id)).intersect(n).limit(1); return row; }
export async function f16(id, n) { const [row] = await db.select({ top: sql`MAX(${jobs.version})` }).from(jobs).where(eq(jobs.team, id)).exceptAll(n).limit(1); return row; }
export async function f17(id, n) { const [row] = await db.select({ top: sql`UPPER(${jobs.name})` }).from(jobs).where(eq(jobs.team, id)).limit(1); return row; }

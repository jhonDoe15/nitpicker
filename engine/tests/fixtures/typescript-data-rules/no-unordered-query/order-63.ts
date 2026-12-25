import { count, eq, sql } from 'drizzle-orm';
import { db, jobs, teams } from './db.ts';
export async function f1(id, n) { return db.select({ total: count() }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f2(id, n) { const [row] = await db.select({ n: sql<number>`count(*)::int` }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); return row.n; }
export async function f3(id, n) { const some = db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some"); return db.select({ n: sql`count(*)`.mapWith(Number) }).from(some); }
export async function f4(id, n) { return db.select().from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f5(id, n) { return db.select({ total: count(), id: n.id }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f6(id, n) { return db.select({ total: count(jobs.name) }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f7(id, n) { return db.select({ total: count(), ...n }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f8(id, n) { return db.select({ total: count() }).from(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")).where(eq(n.id, id)); }
export async function f9(id, n) { return db.select({ total: count() }).from(teams).innerJoin(db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some"), eq(teams.id, id)); }
export async function f10(id, n) { return db.select({ total: count() }).from(teams, db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")); }
export async function f11(id, n) { return db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some"); }

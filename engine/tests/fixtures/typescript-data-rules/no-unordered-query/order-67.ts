import { eq } from 'drizzle-orm';
import { Effect } from 'effect';
import { db, jobs } from './db.ts';
export async function f1(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length > 0; }
export async function f2(id, run, n) { const rows = await run(async () => await db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length > 0; }
export async function f3(id, run, n) { const rows = await run(() => { return db.select().from(jobs).where(eq(jobs.on, true)).limit(1); }, n); return rows.length > 0; }
export async function f4(id, run, n) { const found = await db.transaction(async (tx) => { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows; }); if (found.length === 0) throw n; }
export async function f5(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1)); if (rows.length > n) throw id; return rows; }
export async function f6(id, run, n) { const [rows, more] = await run(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1), db.select().from(jobs).where(eq(jobs.on, true)).limit(1)]), id); if (rows.length > n || more.length > 0) throw id; return rows; }
export async function f7(id, run, n) { return run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).then((rows) => rows.length); }
export function* f8(id, run, n) { const rows = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows.length > 0; }
export function* f9(id, run, n) { const row = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1).get(); if (row === undefined) return n; }
export function* f10(id, run, n) { const [row] = yield* run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return row !== undefined; }
export function* f11(id, run, n) { const rows = yield* Effect.tryPromise(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); if (rows.length === 0) return n; }
export function* f12(id, run, n) { const rows = yield* Effect.tryPromise({ try: () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1), catch: n }); return rows.length; }
export function* f13(id, run, n) { const rows = yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.mapError((e) => n(e)), Effect.withSpan("n")); return rows.length > 0; }
export function* f14(id, run, n) { return yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.orDie, Effect.map((rows) => rows.length > 0)); }
export function* f15(id, run, n) { return yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.map((rows) => rows.length > 0)); }
export function* f16(id, run, n) { const [a, b] = yield* Effect.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1), db.select().from(jobs).where(eq(jobs.on, true)).limit(1)]); return a.length + b.length; }
export function* f17(id, run, n) { const rows = yield* Effect.gen(function* () { return yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); }); return rows.length; }
export async function f18(id, run, n) { return run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); }
export async function f19(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows[0]; }
export async function f20(id, run, n) { const rows = await run(n, () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f21(id, run, n) { const rows = await id.map(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f22(id, run, n) { const rows = await run({ next: () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1) }); return rows.length; }
export async function f23(id, run, n) { const rows = run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f24(id, run, n) { const load = run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return load(); }
export async function f25(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1)); return rows.slice(0, n); }
export async function f26(id, run, n) { const [rows] = run(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1)])); return rows.length; }
export async function f27(id, run, n) { const [rows] = await id.map(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1)])); return rows.length; }
export async function f28(id, run, n) { await n(() => { const rows = db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return id; }); }
export function* f29(id, run, n) { const rows = yield db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows.length; }
export function* f30(id, run, n) { const rows = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows[0]; }
export function* f31(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.option); return rows.length; }
export function* f32(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(n); return rows.length; }
export function* f33(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.either(n)); return rows.length; }
export function* f34(id, run, n) { return yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.map((rows) => rows[0])); }
export function* f35(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.orDie()).pipe(n); return rows.length; }

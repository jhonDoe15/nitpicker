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
export async function f8(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1), { again: () => id }); return rows.length; }
export async function f9(id, run, n) { const rows = await run((tx, on) => tx.select().from(jobs).where(eq(jobs.on, on)).limit(1), id); return rows.length; }
export async function f10(id, run, n) { const rows = await run(({ cursor = 1 }) => db.select().from(jobs).where(eq(jobs.at, cursor)).limit(1)); return rows.length; }
export async function f11(id, run, n) { const rows = await run((on) => db.select().from(jobs).where(sql`${jobs.on} = ${on} and ${jobs.at} <> ${on} and data ->> ${on} = 1`).limit(1)); return rows.length; }
export function* f12(id, run, n) { const rows = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows.length > 0; }
export function* f13(id, run, n) { const row = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1).get(); if (row === undefined) return n; }
export function* f14(id, run, n) { const [row] = yield* run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return row !== undefined; }
export function* f15(id, run, n) { const rows = yield* Effect.tryPromise(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); if (rows.length === 0) return n; }
export function* f16(id, run, n) { const rows = yield* Effect.tryPromise({ try: () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1), catch: n }); return rows.length; }
export function* f17(id, run, n) { const rows = yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.mapError((e) => n(e)), Effect.withSpan("n")); return rows.length > 0; }
export function* f18(id, run, n) { return yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.orDie, Effect.map((rows) => rows.length > 0)); }
export function* f19(id, run, n) { return yield* id.query((tx) => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.map((rows) => rows.length > 0)); }
export function* f20(id, run, n) { const [a, b] = yield* Effect.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1), db.select().from(jobs).where(eq(jobs.on, true)).limit(1)]); return a.length + b.length; }
export function* f21(id, run, n) { const rows = yield* Effect.gen(function* () { return yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); }); return rows.length; }
export async function f22(id, run, n) { return run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); }
export async function f23(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows[0]; }
export async function f24(id, run, n) { const rows = await run(n, () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f25(id, run, n) { const rows = await id.map(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f26(id, run, n) { const rows = await run({ next: () => db.select().from(jobs).where(eq(jobs.on, true)).limit(1) }); return rows.length; }
export async function f27(id, run, n) { const rows = run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return rows.length; }
export async function f28(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(9), (list) => id(list)); return rows.length; }
export async function f29(id, run, n) { const use = (list) => id(list); const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(9), use); return rows.length; }
export async function f30(id, run, n) { function use(list) { return id(list); } const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(9), use); return rows.length; }
export async function f31(id, run, n) { const [rows] = await run(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(9)]), (list) => id(list)); return rows.length; }
export async function f32(id, run, n) { const rows = await run((after) => db.select().from(jobs).where(gt(jobs.id, after)).limit(9)); return rows.length; }
export async function f33(id, run, n) { const rows = await run((after) => db.select().from(jobs).where(after ? lte(jobs.id, after.id) : undefined).limit(9)); return rows.length; }
export async function f34(id, run, n) { const rows = await run((after) => db.select().from(jobs).where('id', '>', after).limit(9)); return rows.length; }
export async function f35(id, run, n) { const rows = await run((after) => db.select().from(jobs).where({ id: { gt: after } }).limit(9)); return rows.length; }
export async function f36(id, run, n) { const rows = await run((after) => db.select().from(jobs).where({ id: MoreThan(after) }).limit(9)); return rows.length; }
export async function f37(id, run, n) { const rows = await run((after) => db.select().from(jobs).where(sql`${jobs.id} > ${after}`).limit(9)); return rows.length; }
export async function f38(id, run, n) { const rows = await run((after) => db.select().from(jobs).where(sql`${jobs.id} <= ${after}`).limit(9)); return rows.length; }
export async function f39(id, run, n) { const rows = await run((after) => db.select().from(jobs).limit(9).offset(after * 9)); return rows.length; }
export async function f40(id, run, n) { const rows = await run(({ after }) => n.run(() => db.select().from(jobs).where(gt(jobs.id, after)).limit(9))); return rows.length; }
export async function f41(id, run, n) { const load = run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)); return load(); }
export async function f42(id, run, n) { const rows = await run(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1)); return rows.slice(0, n); }
export async function f43(id, run, n) { const [rows] = run(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1)])); return rows.length; }
export async function f44(id, run, n) { const [rows] = await id.map(() => Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(1)])); return rows.length; }
export async function f45(id, run, n) { await n(() => { const rows = db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return id; }); }
export function* f46(id, run, n) { const rows = yield db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows.length; }
export function* f47(id, run, n) { const rows = yield* db.select().from(jobs).where(eq(jobs.on, true)).limit(1); return rows[0]; }
export function* f48(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.option); return rows.length; }
export function* f49(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(n); return rows.length; }
export function* f50(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.either(n)); return rows.length; }
export function* f51(id, run, n) { return yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.map((rows) => rows[0])); }
export function* f52(id, run, n) { const rows = yield* id.query(() => db.select().from(jobs).where(eq(jobs.on, true)).limit(1)).pipe(Effect.orDie()).pipe(n); return rows.length; }

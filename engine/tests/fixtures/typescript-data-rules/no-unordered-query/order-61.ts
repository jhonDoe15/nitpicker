import { eq } from 'drizzle-orm';
import { db, jobs } from './db.ts';
import { MAX } from './limits.ts';
const TWO = 2;
export async function f1(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length === 1 ? rows[0].id : null; }
export async function f2(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length !== 1 ? null : rows[0].id; }
export async function f3(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return 1 === rows.length ? rows[0].id : null; }
export async function f4(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(0); return rows; }
export async function f5(id, n) { n = Math.min(n, 9); const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1); if (rows.length > n) throw id; return rows; }
export async function f6(id, n) { for (;;) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n); if (rows.length < n) return rows; n *= 2; } }
export async function f7(id, n) { const rows = await db.selectDistinct({ on: jobs.on }).from(jobs).limit(5); return rows.length < 5 ? rows : null; }
export async function f8(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length === 1) return rows[0].id; return null; }
export async function f9(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length !== 1) return null; const [row] = rows; return row.id; }
export async function f10(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length > 1) { throw new Error("many"); } return rows[0]; }
export async function f11(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length >= 2) throw new Error("many"); return { ...rows[0] }; }
export async function f12(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (2 <= rows.length) throw new Error("many"); return rows[0]; }
export async function f13(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length === 2) return null; return rows[0]; }
export async function f14(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length !== 1 || !rows[0].id) return null; return n; }
export async function f15(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length === 0) return null; else if (rows.length > 1) throw n; return rows[0]; }
export async function f16(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length === 1) { n(); } else { return null; } return rows[0]; }
export async function f17(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return n && rows.length < 2 && rows[0]; }
export async function f18(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const [row] = rows; if (rows.length !== 1) return null; return row.id; }
export async function f19(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const one = rows.length === 1; return one ? rows[0] : null; }
export async function f20(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const count = rows.length; if (count > 1) throw n; return rows[0]; }
export async function f21(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (!(rows.length < 2)) throw n; for (const row of rows) await n(row); }
export async function f22(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(TWO); return rows.length === 1 ? rows[0] : null; }
export async function f23(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(MAX + 1); if (rows.length > MAX) throw n; return rows.map((row) => row.id); }
export async function f24(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n.max + 1); if (rows.length <= n.max) { return rows; } throw n; }
export async function f25(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n); if (rows.length === n) throw n; return rows; }
export async function f26(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n); return rows.length < n ? rows : []; }
export async function f27(id, n) { return db.select().from(jobs).where(eq(jobs.on, true)).limit(2).then((all) => (all.length === 1 ? all[0] : null)); }
export async function f28(id, n) { const [all] = await Promise.all([db.select().from(jobs).where(eq(jobs.on, true)).limit(2), n]); if (all.length !== 1) throw n; return all[0]; }
export async function f29(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length > 0 ? rows[0] : null; }
export async function f30(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length > 2) throw n; return rows[0]; }
export async function f31(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length > 1) n(rows); return rows[0]; }
export async function f32(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length === 1) n(); return rows[0]; }
export async function f33(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length === 1 || rows[0]; }
export async function f34(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length !== 1 && rows[0]; }
export async function f35(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const first = rows[0].id; if (rows.length > 1) throw n; return first; }
export async function f36(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (n.length > 1) throw n; return rows[0]; }
export async function f37(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length > 1 && n) throw n; return rows[0]; }
export async function f38(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length > n) throw n; return rows[0]; }
export async function f39(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.size > 1) throw n; return rows[0]; }
export async function f40(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (rows.length + 1) throw n; return rows[0]; }
export async function f41(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows.length === 1 ? null : rows[0]; }
export async function f42(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); if (n) { if (rows.length > 1) throw n; } return rows[0]; }
export async function f43(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return (rows.length === 1) ?? rows[0]; }
export async function f44(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows[0] ? rows.length === 1 : rows[0].id; }
export async function f45(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(MAX + 1); return rows.length > MAX ? rows.slice(0, MAX) : n; }
export async function f46(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(MAX + 1); if (rows.length > n) throw n; return rows; }
export async function f47(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(MAX + 1); if (rows.length > MAX + 1) throw n; return rows; }
export async function f48(id, n) { const rows = n; if (rows.length > 1) throw n; { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); return rows[0]; } }
export async function f49(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).offset(n).limit(2); return rows.length === 1 ? rows[0] : null; }
export async function f50(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2).limit(5); return rows.length === 1 ? rows[0] : null; }
export async function f51(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 0); return rows; }
export async function f52(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const p = !p; if (p) return rows; return null; }
export async function f53(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const p = q; const q = p; if (p) return rows; return null; }
export async function f54(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(n + 1); n = 9; if (rows.length > n) throw id; return rows; }
export async function f55(id, n) { const rows = await db.select().from(jobs).where(eq(jobs.on, true)).limit(2); const [a] = rows; return id.map((rows) => (rows.length < 2 ? a : null)); }
export async function f56(id, n) { const rows = await db.selectDistinctOn([jobs.on]).from(jobs).limit(5); return rows.length < 5 ? rows : null; }

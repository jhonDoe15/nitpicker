export async function f1(pool) { return pool.query("select * from a limit 0"); }
export async function f2(prisma, id) { const rows = await prisma.job.findMany({ where: { id: { gt: id } }, take: 2 }); return rows.length === 1 ? rows[0] : null; }
export async function f3(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows.length === 1 ? rows[0] : null; }
export async function f4(pool, id) { const found = await pool.query("select id from a where b = $1 limit 2", [id]); if (found.rows.length > 1) throw id; return found.rows[0]; }
export async function f5(db, prisma, id) { const rows = await prisma.log.findMany({ where: { a: id }, take: 5, distinct: ["on"] }); return rows.length < 5 ? rows : null; }
export async function f6(db, prisma, id) { const rows = await db.selectFrom("log").distinctOn("a").selectAll().limit(5).execute(); return rows.length < 5 ? rows : null; }
export async function f7(db, prisma, id) { const rows = await db.execute("select distinct on (a) id from log limit 5"); return rows.length < 5 ? rows : null; }
export async function f8(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows[0]; }

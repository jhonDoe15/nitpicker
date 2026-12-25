export async function f1(pool) { return pool.query("select * from a limit 0"); }
export async function f2(prisma, id) { const rows = await prisma.job.findMany({ where: { id: { gt: id } }, take: 2 }); return rows.length === 1 ? rows[0] : null; }
export async function f3(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows.length === 1 ? rows[0] : null; }
export async function f4(pool, id) { const found = await pool.query("select id from a where b = $1 limit 2", [id]); if (found.rows.length > 1) throw id; return found.rows[0]; }
export async function f5(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows[0]; }

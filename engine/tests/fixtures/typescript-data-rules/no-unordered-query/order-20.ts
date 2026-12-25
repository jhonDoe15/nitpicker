export async function f1(prisma, id, n) { const rows = await prisma.user.findMany({ where: { active: true }, take: n }); return rows.length === n; }
export async function f2(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1", [id]); return rows.length > 0; }
export async function f3(pool, id) { const found = await pool.query("select id from a where b = $1 limit 1", [id]); return found.rowCount > 0 && found.rows[0] !== undefined; }
export async function f4(prisma, id) { const rows = await prisma.$queryRaw`select id from a where b = ${id} limit 1`; return rows.length > 0; }
export async function f5(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1", [id]); return rows[0]; }
export async function f6(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1 offset 3", [id]); return rows.length; }
export async function f7(pool, id) { const { rows } = await pool.query("select a.id from a join (select id from b limit 1) c on c.id = a.id", [id]); return rows.length; }
export async function f8(prisma, id, n) { return prisma.user.findMany({ where: { id: { equals: id } }, take: 1 }); }
export async function f9(prisma, id, n) { return prisma.user.findMany({ where: { AND: [{ on: true }, { id }] }, take: 1 }); }
export async function f10(prisma, id, n) { return prisma.user.findMany({ where: { ...n, id }, take: 1 }); }
export const f11 = (pool, id) => pool.query("select * from users u where u.id = $1 and u.on = true limit 1", [id]);
export const f12 = (pool, id) => pool.query('select * from users where "id" = $1 limit 1', [id]);
export async function f13(prisma, id, n) { return prisma.user.findMany({ where: { id: { in: id } }, take: 1 }); }
export async function f14(prisma, id, n) { return prisma.user.findMany({ where: { id, ...n }, take: 1 }); }
export async function f15(prisma, id, n) { return prisma.user.findMany({ where: { OR: [{ id }, { on: true }] }, take: 1 }); }
export const f16 = (pool, id) => pool.query("select * from users where id = $1 or parent = $1 limit 1", [id]);
export const f17 = (pool, id) => pool.query("select * from users u join posts p on p.user_id = u.id where u.id = $1 limit 1", [id]);
export const f18 = (pool, id) => pool.query("select * from users where user_id = $1 limit 1", [id]);
export async function f19(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); for (const row of rows) { await prisma.version.delete({ where: { id: row.id } }); } }
export async function f20(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); for (const { id } of rows) { await prisma.version.update({ where: { id }, data: { on: true } }); } }
export async function f21(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); return Promise.all(rows.map((row) => prisma.version.delete({ where: { id: row.id } }))); }
export async function f22(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); const ids = rows.map((row) => row.id); for (const id of ids) { await prisma.version.delete({ where: { id } }); } return ids; }
export async function f23(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); await prisma.version.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } }); return rows; }
export async function f24(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); await prisma.version.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } }); return rows.map((row) => row.name); }
export async function f25(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); await prisma.version.deleteMany({ where: { id: { notIn: rows.map((row) => row.id) } } }); }
export async function f26(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); await prisma.version.update({ where: { id: n }, data: { parentId: rows[0].id } }); }
export async function f27(prisma, id, n) { const rows = await prisma.version.findMany({ where: { on: false }, take: 500 }); for (const row of rows) { log(row.id); } }
export async function f28(prisma, id, n) { const paging = { take: n }; paging["orderBy"] = { id: "asc" }; return prisma.a.findMany(paging); }
export async function f29(prisma, id, n) { const paging = { take: n }; paging[id] = n; return prisma.a.findMany(paging); }
export async function f30(prisma, id, n) { const paging = { take: n }; order(paging); return prisma.a.findMany(paging); }
export async function f31(prisma, id, n) { let paging = { take: n }; return prisma.a.findMany(paging); }
export async function f32(prisma, id, n) { return prisma.a.findMany(n); }
export async function f33(prisma, id, n) { const paging = { take: 1, where: { id } }; return prisma.a.findMany(paging); }
export async function f34(prisma, id, n) { const paging = { take: n }; paging.where = { id }; const copy = { ...paging }; return prisma.a.findMany(paging); }
export async function f35(prisma, id, n) { const paging = { take: n } as const; await prisma.b.findMany(paging); return prisma.a.findMany(paging); }

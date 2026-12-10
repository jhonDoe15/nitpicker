export async function getUser(id: string) {
  return prisma.user.findUnique({ where: { id } });
}
export const listOrders = async (userId: string) => {
  const rows = await prisma.order.findMany({ where: { userId } });
  return rows.map((row) => ({ ...row, total: Math.round(row.total) }));
};
export async function loadProfile(id: string) {
  const res = await fetch('/api/profiles/' + id);
  return res.json();
}
export async function touchUser(id: string) {
  const user = await prisma.user.findUnique({ where: { id } });
  await prisma.user.update({ where: { id }, data: { seenAt: new Date() } });
  return user;
}
export async function cachedUser(id: string) {
  const user = await prisma.user.findUnique({ where: { id } });
  cache.set(id, user);
  return user;
}
export async function auditedOrders(id: string) {
  const rows = await prisma.order.findMany({ where: { id } });
  rows.forEach((row) => prisma.audit.create({ data: { row } }));
  return rows;
}
export async function loadInto(ctx: { id: string; user?: unknown }) {
  ctx.user = await prisma.user.findUnique({ where: { id: ctx.id } });
  return ctx.user;
}
export async function keysOf(id: string) {
  const row = await prisma.user.findUnique({ where: { id } });
  Object.assign(shared, row);
  return row;
}
export async function readJson(id: string) {
  const res = await fetch('/api/json/' + id);
  const body = await res.json();
  return body;
}
export async function destructured(id: string) {
  const [first, , { name, ...others }, ...tail] = [1, 2, { name: id }, 3];
  const { picked = 1 } = { picked: 2 };
  let count = 0;
  count++;
  const row = await prisma.user.findUnique({ where: { id } });
  return !row && [first, name, others, tail, picked, count].length;
}
export async function deleter(id: string) {
  const row = await prisma.user.findUnique({ where: { id } });
  delete cache[id];
  return row;
}
export async function getTeam(id: string) {
  const team = await prisma.team.findFirst({ where: { id } });
  if (!team) throw new Error('not found');
  return team;
}
let lastId = "";
export async function rememberUser(id: string) {
  lastId = id;
  return prisma.user.findUnique({ where: { id } });
}
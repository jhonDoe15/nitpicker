import { getUser, listOrders, loadProfile, touchUser, cachedUser, auditedOrders, rememberUser, getTeam, loadInto, keysOf, readJson, destructured, deleter } from './users';
async function getSession(id: string) { return prisma.session.findFirst({ where: { id } }); }
export async function page(id: string) { const user = await getSession(id); const orders = await listOrders(id); }
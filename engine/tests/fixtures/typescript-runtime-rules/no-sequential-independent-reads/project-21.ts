import { getUser, listOrders, loadProfile, touchUser, cachedUser, auditedOrders, rememberUser, getTeam, loadInto, keysOf, readJson, destructured, deleter } from './users';
async function local(id: string) { const user = await prisma.user.findUnique({ where: { id } }); return audit(user); }
export async function page(id: string) { const user = await local(id); const orders = await listOrders(id); }
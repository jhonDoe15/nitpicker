import { getUser, listOrders, loadProfile, touchUser, cachedUser, auditedOrders, rememberUser, getTeam, loadInto, keysOf, readJson, destructured, deleter } from './users';
import { missing } from './nowhere';
export async function page(id: string) { const user = await missing(id); const orders = await listOrders(id); }
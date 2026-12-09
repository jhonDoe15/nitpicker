import { findUser, listOrders } from './index';
export async function page(id: string) { const user = await findUser(id); const orders = await listOrders(id); }
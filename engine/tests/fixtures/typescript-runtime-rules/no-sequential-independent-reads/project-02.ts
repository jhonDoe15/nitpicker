import { mutable } from './lists';
import { listOrders } from './users';
export async function page(id: string) { const a = await mutable(id); const b = await listOrders(id); }
import { late } from './late';
import { listOrders } from './users';
export async function page(id: string) { const a = await late(id); const b = await listOrders(id); }
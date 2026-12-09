import type { load } from './users';
import { listOrders } from './users';
export async function page(id: string) { const a = await load(id); const b = await listOrders(id); }
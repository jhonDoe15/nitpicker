import value from './data.json';
import { listOrders } from './users';
export async function page(id: string) { const a = await value(id); const b = await listOrders(id); }
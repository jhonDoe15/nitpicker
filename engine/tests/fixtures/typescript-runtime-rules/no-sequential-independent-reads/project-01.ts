import { 'readUser' as readUser } from './defaults';
import { listOrders } from './users';
export async function page(id: string) { const a = await readUser(id); const b = await listOrders(id); }
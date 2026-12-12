import * as everything from './users';
import { listOrders } from './users';
export async function page(id: string) { const a = await everything(id); const b = await listOrders(id); }
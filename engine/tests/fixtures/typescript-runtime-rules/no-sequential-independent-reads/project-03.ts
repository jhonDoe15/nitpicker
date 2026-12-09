import { ShapeAlias } from './lists';
import { listOrders } from './users';
export async function page(id: string) { const a = await ShapeAlias(id); const b = await listOrders(id); }
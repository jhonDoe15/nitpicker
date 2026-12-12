import { listOrders } from './users';
const load = makeLoader();
export async function page(id: string) { const a = await load(id); const b = await listOrders(id); }
import { readOrders, team } from './lists';
export async function page(id: string) { const a = await readOrders(id); const b = await team(id); }
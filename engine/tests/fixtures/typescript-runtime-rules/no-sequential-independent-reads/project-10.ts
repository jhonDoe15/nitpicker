import { listOrders } from './users';
let load = async (id: string) => prisma.user.findUnique({ where: { id } });
export async function page(id: string) { const a = await load(id); const b = await listOrders(id); }
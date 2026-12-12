import type { Row } from './types';
import unused, * as everything from './users';
import { getUser as aliasedUser, listOrders as orderList } from './users';
type Shape = { id: string };
const readOrders = async (userId: string) => prisma.order.findMany({ where: { userId } });
async function readTeam(id: string) {
  return prisma.team.findFirst({ where: { id } });
}
export let mutable = async (id: string) => prisma.user.findUnique({ where: { id } });
export { readOrders, readTeam as team, aliasedUser as again, orderList };
export { loadProfile as profile } from './users';
export type { Shape as ShapeAlias };
export default readOrders;
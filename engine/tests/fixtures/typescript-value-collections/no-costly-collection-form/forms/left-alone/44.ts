import { find } from './tree';
export function owners(orders: Order[], users: Tree) {
  return orders.map((order) => find(users, { id: order.userId }));
}
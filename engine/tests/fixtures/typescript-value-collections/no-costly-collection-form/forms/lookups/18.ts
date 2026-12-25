import find from 'lodash/find';
export function table(orders: Order[], users: User[]) {
  return orders.map((order) => find(users, { id: order.userId }));
}
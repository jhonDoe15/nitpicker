export function owners(orders: Order[], users: User[]) {
  return orders.map((order) => users.find(({ id = order.userId }) => id === order.userId));
}
export function table(orders: Order[], users: User[]) {
  return orders.map((order) => users.find(({ id }) => id === order.userId)?.name);
}
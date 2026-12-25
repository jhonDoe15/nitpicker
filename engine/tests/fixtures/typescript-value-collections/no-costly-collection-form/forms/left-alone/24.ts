export function preview(orders: Order[], users: User[]) {
  return orders.slice(0, 3).map((order) => users.find((user) => user.id === order.userId)?.name);
}
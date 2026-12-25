export function preview(orders: Order[], users: User[], count: number) {
  return orders.slice(0, count).map((order) => users.find((user) => user.id === order.userId));
}
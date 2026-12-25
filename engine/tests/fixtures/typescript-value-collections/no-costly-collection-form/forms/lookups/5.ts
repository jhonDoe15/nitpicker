export function owners(orders: Order[], usersByEmail: Record<string, User>) {
  return orders.map((order) => Object.values(usersByEmail).find((user) => user.id === order.userId));
}
export function firstOpen(orders: Order[], users: User[]) {
  for (const order of orders) {
    if (order.open) return users.find((user) => user.id === order.userId);
  }
  return undefined;
}
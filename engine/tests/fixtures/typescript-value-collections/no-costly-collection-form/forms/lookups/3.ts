export function table(orders: Order[], users: User[] | null) {
  return orders.map((order) => (users ?? []).find((user) => user.id === order.userId));
}
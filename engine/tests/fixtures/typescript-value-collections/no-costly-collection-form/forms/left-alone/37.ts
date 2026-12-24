export function table(orders: Order[], users: User[] | null) {
  return orders.map((order) => (users ?? load(order)).find((user) => user.id === order.userId));
}
export function owners(orders: Order[], users: User[]) {
  return orders.map((order) => users.find((user) => user.name.slice(0, order.size) === order.name));
}
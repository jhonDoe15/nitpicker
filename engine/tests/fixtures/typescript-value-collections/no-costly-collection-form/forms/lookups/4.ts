export function table(orders: Order[], users?: User[]) {
  return orders.map((order) => (users || []).some((user) => user.id === order.userId));
}
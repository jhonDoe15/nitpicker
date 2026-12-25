export function all(orders: Order[], staff: User[], guests: User[]) {
  const users = [...staff, ...guests];
  return orders.map((order) => users.find((user) => user.id === order.userId));
}
export function owners(orders: Order[], users: User[]) {
  return orders.map((o) => users.find((user) => user.id === o.userId || user.email === o.email));
}
export function owners(orders: Order[], sessions: Map<string, User>) {
  const found = [];
  for (const order of orders) {
    found.push([...sessions.values()].find((user) => user.id === order.userId));
  }
  return found;
}
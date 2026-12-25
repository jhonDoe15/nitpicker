export function f(orders: Order[]) {
  const users = load();
  for (const o of orders) {
    const user = users.find((u) => u.id === o.userId);
    if (user) user.id = makeId(o);
  }
}

export function names(orders: Order[], users: User[]) {
  const names = [];
  for (const order of orders) {
    const email = order.email.toLowerCase();
    names.push(users.find((user) => user.email.toLowerCase() === email)?.name);
  }
  return names;
}
export function names(orders: Order[], users: User[]) {
  const names = new Map();
  orders.forEach((order) => {
    for (const user of users) {
      if (order.userId === user.id) {
        names.set(order.id, user.name);
        break;
      }
    }
  });
  return names;
}
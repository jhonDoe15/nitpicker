export function pairs(users: User[], orders: Order[]) {
  const result = [];
  for (const user of users) {
    for (const order of orders) {
      if (order.userId === user.id) {
        result.push([user, order]);
      }
    }
  }
  return result;
}
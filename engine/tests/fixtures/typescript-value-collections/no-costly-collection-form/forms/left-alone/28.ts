export function check(orders: Order[], users: User[]) {
  for (const order of orders) {
    if (order.total < 0) {
      const user = users.find((item) => item.id === order.userId);
      throw new Error(`wrong total for ${user?.name}`);
    }
  }
}
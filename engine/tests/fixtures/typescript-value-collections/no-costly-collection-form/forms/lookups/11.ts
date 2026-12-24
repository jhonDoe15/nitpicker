export function table(orders: Order[], users: User[]) {
  return orders.map(({ userId }) => users.find(({ id: candidate }) => candidate === userId)?.name);
}
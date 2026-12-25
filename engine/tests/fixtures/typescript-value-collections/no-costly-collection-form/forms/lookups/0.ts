export function table(input: { orders: Order[]; users: User[] }) {
  return input.orders.map((order) => input.users.find((user) => user.id === order.userId)?.name);
}
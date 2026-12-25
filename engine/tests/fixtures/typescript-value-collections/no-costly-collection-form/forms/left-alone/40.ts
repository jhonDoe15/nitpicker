export function rates(orders: Order[], rates: Rate[]) {
  return orders.map((order) => rates.find((r) => r.code === order.code && r.from <= order.day));
}
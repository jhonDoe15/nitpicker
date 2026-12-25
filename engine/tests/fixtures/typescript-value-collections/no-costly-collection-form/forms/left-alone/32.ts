export function prices(orders: Order[]) {
  return orders.map((order) => Object.values(order.lines).find((line) => line.id === order.main));
}
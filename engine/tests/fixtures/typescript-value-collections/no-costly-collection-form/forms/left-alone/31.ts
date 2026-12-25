export function prices(orders: Order[]) {
  return orders.map((order) => order.lines.find((line) => line.id === order.mainLineId));
}
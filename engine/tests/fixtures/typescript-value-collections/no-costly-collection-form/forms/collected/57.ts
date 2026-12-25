export function pay(orders: Order[]) {
  for (const order of orders) {
    for (const line of order.lines) {
      if (line.orderId === order.id) pay(line);
    }
  }
}
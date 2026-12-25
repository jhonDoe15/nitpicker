export const rows = (orders: Order[]) =>
  orders.flatMap((order) => [order.id, order.total.toLocaleString('de', { style: 'percent' })]);

export const show = (orders: Order[]) =>
  orders.map((order) => order.paidAt.toLocaleTimeString(undefined, { timeStyle: 'short' }));

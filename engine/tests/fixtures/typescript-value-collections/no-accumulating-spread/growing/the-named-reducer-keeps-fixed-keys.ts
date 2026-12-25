const add = (sum: Sum, order: Order) => ({ ...sum, total: sum.total + order.total });
export const totals = (orders: Order[]) => orders.reduce(add, { total: 0 });

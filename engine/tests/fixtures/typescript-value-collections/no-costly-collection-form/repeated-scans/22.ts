export function f(orders: Order[], ids) { return orders.filter((order) => ids.includes(order.id)); }
type Order = { id: string };
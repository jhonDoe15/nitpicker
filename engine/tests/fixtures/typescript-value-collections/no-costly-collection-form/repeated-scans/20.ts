export function f(orders: Order[], ids: string[]) { return orders.filter((order) => ids.includes(order.id, 2)); }
type Order = { id: string };
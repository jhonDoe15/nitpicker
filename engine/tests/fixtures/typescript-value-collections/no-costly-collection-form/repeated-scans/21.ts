export function f(orders: Order[], ids: Set<string>) { return orders.filter((order) => ids.has(order.id)); }
type Order = { id: string };
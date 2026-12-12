export function f(orders: Order[], ids: readonly string[]) { return orders.filter((order) => ids.includes(order.customerId)); }
type Order = { customerId: string };
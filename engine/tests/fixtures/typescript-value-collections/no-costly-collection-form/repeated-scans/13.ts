export function f(orders: Order[]) { const ids = ["a", "b"]; return orders.filter((order) => ids.includes(order.id)); }
type Order = { id: string };
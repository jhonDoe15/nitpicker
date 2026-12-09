export function f(orders: Order[], text: string) { const ids = text.split(","); return orders.filter((order) => ids.includes(order.id)); }
type Order = { id: string };
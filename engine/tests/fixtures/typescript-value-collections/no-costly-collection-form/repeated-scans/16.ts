export function f(orders: Order[], ids: string[]) { for (const order of orders) { ids.push(order.id); if (ids.includes(order.id)) return order; } return undefined; }
type Order = { id: string };
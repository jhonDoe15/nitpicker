export function f(orders: Order[], name: string) { for (const order of orders) { if (name.includes(order.id)) return order; } return undefined; }
type Order = { id: string };
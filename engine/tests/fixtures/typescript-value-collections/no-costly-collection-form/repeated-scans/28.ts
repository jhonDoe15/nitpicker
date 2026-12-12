export function f(orders: Order[], set: Set<string>) { const ids = [...set]; return orders.filter((order) => ids.includes(order.id)); }
type Order = { id: string };
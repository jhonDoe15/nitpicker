export function f(orders: Order[]) { const ids: Array<string> = load(); return orders.some((order) => ids.includes(order.id)); }
declare function load(): string[];
type Order = { id: string };
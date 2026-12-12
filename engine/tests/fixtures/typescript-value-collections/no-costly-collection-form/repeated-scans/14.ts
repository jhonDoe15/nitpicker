const IDS = "a,b,c".split(","); export function f(orders: Order[]) { return orders.filter((order) => IDS.includes(order.id)); }
type Order = { id: string };
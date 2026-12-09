export function f(orders: Order[], lines: Line[]) { return orders.map((order) => lines.filter((line) => line.orderId === order.id)); }
type Order = { id: string }; type Line = { orderId: string };
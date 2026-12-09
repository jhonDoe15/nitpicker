export function f(orders: Order[], lines: Line[]) { for (const order of orders) { send(lines.filter((line) => order.id === line.orderId)); } }
declare function send(lines: Line[]): void;
type Order = { id: string }; type Line = { orderId: string };
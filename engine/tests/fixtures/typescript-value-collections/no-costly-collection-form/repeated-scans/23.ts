export function f(orders: Order[], rows: Row[]) { return orders.map((order) => rows.filter((row) => row.total > order.total)); }
type Order = { total: number }; type Row = { total: number };
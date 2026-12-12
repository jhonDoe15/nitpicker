export function f(orders: Order[], ids: string[]) { return orders.filter((order) => ids.includes("fixed")); }
type Order = { id: string };
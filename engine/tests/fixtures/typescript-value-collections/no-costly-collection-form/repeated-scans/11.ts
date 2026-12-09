export function f(orders: Order[], ids: string[]) { return ids.includes(orders[0]?.id ?? ""); }
type Order = { id: string };
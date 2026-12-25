enum Kind { A = 'a', B = 'b' }
const KINDS = Object.values(Kind).map((k) => k.toString());
export const known = (orders: Order[]) => orders.filter((o) => KINDS.includes(o.kind));

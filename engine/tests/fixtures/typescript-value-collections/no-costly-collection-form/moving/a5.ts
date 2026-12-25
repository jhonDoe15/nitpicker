const STATUSES = [{ key: 'open', on: true }, { key: 'paid', on: false }]; const ACTIVE = STATUSES.filter((s) => s.on);
export const known = (orders: Order[]) => orders.map((o) => ACTIVE.find((s) => s.key === o.status));

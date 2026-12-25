const STATUSES = [{ key: 'open' }, { key: 'paid' }]; const KEYS = STATUSES.map((s) => s.key);
export const known = (orders: Order[]) => orders.filter((o) => KEYS.includes(o.status));

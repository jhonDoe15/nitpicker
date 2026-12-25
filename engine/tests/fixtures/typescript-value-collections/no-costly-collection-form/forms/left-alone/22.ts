const STATUSES = [{ key: 'open', label: 'Open' }, { key: 'paid', label: 'Paid' }] as const;
export const labels = (orders: Order[]) =>
  orders.map((order) => STATUSES.find((item) => item.key === order.status)?.label);
const STATUSES = [{ key: 'open', label: 'Open' }, { key: 'paid', label: 'Paid' }];
export function labels(orders: Order[], show: Show) {
  orders.forEach((order) => show(STATUSES.find((item) => item.key === order.status)?.label));
}
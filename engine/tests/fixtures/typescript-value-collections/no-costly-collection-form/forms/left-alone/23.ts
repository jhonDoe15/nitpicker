export function labels(orders: Order[]) {
  const statuses: Status[] = [{ key: 'open', label: 'Open' }];
  return orders.map((order) => statuses.some((item) => item.key === order.status));
}
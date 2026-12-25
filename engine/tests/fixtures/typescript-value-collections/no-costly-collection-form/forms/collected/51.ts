export function group(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    if (!groups.some((item) => item.id === order.id)) groups.push({ id: order.id });
    prune(groups);
  }
  return groups;
}
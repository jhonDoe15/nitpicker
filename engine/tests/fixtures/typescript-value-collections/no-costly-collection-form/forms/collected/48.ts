export function ranks(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    const known = groups.find((item) => item.productId === order.productId);
    if (!known) groups.push({ productId: order.productId, total: 0 });
    groups.sort((a, b) => a.total - b.total);
  }
  return groups;
}
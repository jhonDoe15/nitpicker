export function move(orders: Order[]) {
  const groups: Group[] = [];
  for (const order of orders) {
    const known = groups.find((item) => item.productId === order.productId);
    if (known) known.productId = order.nextId;
    else groups.push({ productId: order.productId, total: 0 });
  }
  return groups;
}
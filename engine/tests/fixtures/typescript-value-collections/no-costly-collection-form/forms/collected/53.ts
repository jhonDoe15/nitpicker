export function perProduct(orders: Order[]) {
  const groups: Group[] = [];
  orders.forEach((order) => {
    const group = groups.find((item) => item.productId === order.productId);
    if (group) group.total += order.total;
    else groups.push({ productId: order.productId, total: order.total });
  });
  return groups;
}
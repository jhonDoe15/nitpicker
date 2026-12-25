export function pick(orders: Order[]) {
  const picked: Picked[] = [];
  for (const order of orders) {
    if (!picked.some((item) => item.parentId === order.id)) picked.push({ parentId: order.parentId });
  }
  return picked;
}
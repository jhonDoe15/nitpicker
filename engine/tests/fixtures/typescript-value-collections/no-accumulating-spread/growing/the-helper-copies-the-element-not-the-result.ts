function add(order: Order, tag: string) { return { ...order, [tag]: true }; }
export function tagged(orders: Order[]) {
  let last;
  for (const order of orders) last = add(order, 'seen');
  return last;
}

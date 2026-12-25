const SHORT = { dateStyle: 'short' } as const;
export function show(orders: Order[]) {
  const lines: string[] = [];
  for (const order of orders) lines.push(order.paidAt.toLocaleDateString('en-GB', SHORT));
  return lines;
}

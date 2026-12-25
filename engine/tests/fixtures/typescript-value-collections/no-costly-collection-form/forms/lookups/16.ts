export function each(orders: Order[], lines: Line[]) {
  let i = 0;
  while (i < orders.length) {
    use(lines.filter((line) => line.orderId === orders[i]!.id));
    i += 1;
  }
}
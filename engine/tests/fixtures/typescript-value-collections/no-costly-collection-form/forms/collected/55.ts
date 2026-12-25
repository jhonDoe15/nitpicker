export function unique(orders: Order[]) {
  const buyers: Buyer[] = [];
  for (const { userId } of orders) {
    if (buyers.some((buyer) => buyer.userId === userId)) continue;
    const buyer = { userId, since: today() };
    buyers.push(buyer);
  }
  return buyers;
}
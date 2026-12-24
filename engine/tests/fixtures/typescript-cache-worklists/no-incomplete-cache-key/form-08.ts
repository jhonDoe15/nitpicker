const prices = new Map<string, number>();
export function price(sku: string, currency: string) {
  const known = prices.get(sku);
  if (known !== undefined) return known;
  const found = convert(sku, currency);
  prices.set(sku, found);
  return found;
}

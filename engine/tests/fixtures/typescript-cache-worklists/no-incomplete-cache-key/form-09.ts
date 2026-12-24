const prices = new Map<string, number>();
export function price(shop: string, sku: string, currency: string) {
  const key = `${shop}:${sku}`;
  const known = prices.get(key);
  if (known !== undefined) return known;
  if (prices.size > 1000) prices.clear();
  const found = convert(shop, sku, currency);
  prices.set(key, found);
  return found;
}

export const show = (prices: Price[]) =>
  prices.map((p) => p.amount.toLocaleString('en-US', { style: 'currency', currency: p.currency }));

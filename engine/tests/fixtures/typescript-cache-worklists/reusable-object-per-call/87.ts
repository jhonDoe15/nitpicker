export const show = (totals: number[]) =>
  totals.map((total) => total.toLocaleString('en-US', { style: 'currency', currency: 'USD' }));

export const show = (totals: number[], locale: string) =>
  totals.map((total) => total.toLocaleString(locale, { maximumFractionDigits: 2 }));

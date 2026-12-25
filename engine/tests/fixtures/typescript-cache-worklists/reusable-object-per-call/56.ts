export const show = (rows: Row[]) =>
  rows.map((row) => row.total.toLocaleString(row.locale, { style: 'percent' }));

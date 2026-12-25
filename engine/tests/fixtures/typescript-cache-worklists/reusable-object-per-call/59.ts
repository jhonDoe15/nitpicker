export const later = (rows: Row[], total: number) =>
  rows.map((row) => () => total.toLocaleString('en', { style: 'percent' }));

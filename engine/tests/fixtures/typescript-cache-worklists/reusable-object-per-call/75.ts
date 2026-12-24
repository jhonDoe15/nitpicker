export function first(all: Row[]) {
  for (const row of all) if (row.ok) return row.total.toLocaleString('en', { style: 'percent' });
  for (const row of all) if (row.bad) throw new Error(row.total.toLocaleString('en', { style: 'percent' }));
}

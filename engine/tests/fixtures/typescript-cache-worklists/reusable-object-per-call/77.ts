export function all(rows: number[]) {
  for (let i = 0; i < rows.length; i++) show(rows[i].toLocaleString('en', { style: 'percent' }));
}

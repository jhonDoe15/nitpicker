export function months(at: Date[]) {
  for (let i = 11; i >= 0; i--) show(at[i].toLocaleString('en', { style: 'percent' }));
}

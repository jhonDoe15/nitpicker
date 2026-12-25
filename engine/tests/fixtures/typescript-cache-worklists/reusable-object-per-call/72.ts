export function days(at: Date[]) {
  for (let i = 0; i < 7; i++) show(at[i].toLocaleString('en', { style: 'percent' }));
}

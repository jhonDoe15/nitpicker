const DAYS = [1, 2, 3];
export function names() {
  for (const day of DAYS) print(at(day).toLocaleDateString('en', { weekday: 'long' }));
}

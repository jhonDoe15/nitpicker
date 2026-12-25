const MONTHS = 12;
export const all = (at: number) => [
  [...Array(7)].map((_, i) => i.toLocaleString('en', { style: 'percent' })),
  [...Array(MONTHS).keys()].map((i) => i.toLocaleString('en', { style: 'percent' })),
  Array(12).fill(0).map((_, i) => i.toLocaleString('en', { style: 'percent' })),
  new Array(7).fill(null).map((_, i) => i.toLocaleString('en', { style: 'percent' })),
  Array.from({ length: MONTHS }).map((_, i) => i.toLocaleString('en', { style: 'percent' })),
  Object.keys({ a: 1, b: 2 }).map((key) => key.toLocaleString('en', { style: 'percent' })),
];

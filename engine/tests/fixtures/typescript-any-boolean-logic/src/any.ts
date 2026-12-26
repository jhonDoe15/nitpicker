export function known(i: any) {
  if (!i || (i && i.type === 'doc')) return 1;
  return 0;
}

export const between = (n: any) => n > 3 && n > 5;
export const least = (x: any) => x === 1 || x >= 1;

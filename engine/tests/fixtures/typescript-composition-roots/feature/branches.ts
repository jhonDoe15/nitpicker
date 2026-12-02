// Not a composition root: branches are fine here.
declare const flag: boolean;
export const pick = (value?: number): number => (flag ? (value ?? 1) : 2);
export function loop(items: string[]): number {
  let total = 0;
  for (const item of items) {
    if (item) total += 1;
  }
  return total;
}

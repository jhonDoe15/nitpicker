enum Color {
  Red,
  Green,
}
enum Named {
  First = 'first',
  Second = 'second',
}
type Branded = boolean & { readonly brand: 'flag' };

export function numbers(count: number, maybe: number | undefined, big: bigint, literal: 1 | 2, zeroish: 0 | 1): number {
  let total = 0;
  if (count) {
    total += 1;
  }
  if (maybe) {
    total += 1;
  }
  if (big) {
    total += 1;
  }
  if (literal) {
    total += 1;
  }
  if (zeroish) {
    total += 1;
  }
  while (!count) {
    break;
  }
  do {
    total += 1;
  } while (maybe && count);
  for (let index = 0; index; index += 1) {
    total += index;
  }
  return count ? total : -total;
}

export function enums(color: Color | undefined, named: Named | null, plain: Color): boolean {
  if (color) {
    return true;
  }
  if (named) {
    return true;
  }
  return plain ? true : false;
}

export function others(
  text: string,
  maybeText: string | undefined,
  flag: boolean | undefined,
  value: unknown,
  anything: any,
  list: string[] | undefined,
  mixed: string | number,
  branded: Branded,
  object: { readonly size: number },
  nothing: null,
  truthy: true | undefined,
): number {
  let found = 0;
  if (text && maybeText && flag && value && anything && list) {
    found += 1;
  }
  if (mixed) {
    found += 1;
  }
  if (branded) {
    found += 1;
  }
  if (object) {
    found += 1;
  }
  if (nothing) {
    found += 1;
  }
  if (truthy) {
    found += 1;
  }
  return found;
}

export function generic<T>(value: T, bounded: T extends number ? T : never): boolean {
  if (value) {
    return true;
  }
  return Boolean(bounded);
}

export function constrained<T extends number | undefined>(value: T): boolean {
  return value ? true : false;
}

export function filters(flags: number, mask: number, left: string, right: string, count: number, other: number): number {
  const masked = (flags & mask) || 0;
  const sorted = [left, right].sort((a, b) => a.localeCompare(b) || 0);
  const compared = left.localeCompare(right) || right.localeCompare(left) || count;
  const fallback = count || other || 0;
  const chained = count - other || compareThem(left, right) || 1;
  if (flags & mask) {
    return masked;
  }
  return sorted.length + compared + fallback + chained;
}

function compareThem(left: string, right: string): number {
  return left.length - right.length;
}

export function sideEffects(count: number, run: () => void, maybe: number | undefined): void {
  count && run();
  maybe || run();
  const kept = count && maybe;
  const nested = (count || maybe) && run;
  const defaulted = maybe ?? count;
  if (defaulted ?? count) {
    run();
  }
  if (kept !== undefined && nested !== undefined) {
    run();
  }
}

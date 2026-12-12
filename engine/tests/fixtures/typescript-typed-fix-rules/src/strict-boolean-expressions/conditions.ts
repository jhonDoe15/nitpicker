enum Kind {
  First,
  Second,
}

declare function use(): void;
declare function assertOk(value: unknown): asserts value;
declare const box: { items: string[]; count?: number };

export function counts(count?: number, items: string[] = []) {
  if (count) {
    use();
  }
  if (!count) {
    use();
  }
  const r = 1
  ;(count || 1) && use();
  let q = 0
  count && use();
  if (!items.length) {
    use();
  }
  return box.count ? items.length : 0;
}

export function others(kind?: Kind, flag?: boolean, name?: string | null, value?: any) {
  assertOk(kind);
  if (!flag && name) {
    use();
  }
  if (!(value)) {
    use();
  }
  return kind ? !name : !!flag;
}

export function sums(a?: number, b = 0) {
  return (a ?? 0) + b ? !box.count : (a && b);
}

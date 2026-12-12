declare const src: number[][];
declare function use(value: unknown): void;

export const defaulted = src.reduce(function (acc, x = arguments[0]) {
  return acc.concat(x);
}, []);

export function sibling() {
  let out: number[] = [];
  {
    const item = 1;
    use(item);
  }
  for (var v of src) out = out.concat(v);
  return out;
}

export function counted() {
  let out: number[] = [];
  for (let i = 0; i < src.length; i++) {
    out = out.concat(src[i]);
  }
  const item = 2;
  return [out, item];
}

export function mapped() {
  let out: number[] = [];
  for (const v of src) {
    type M = { [item in 'a']: 1 };
    use({} as M);
    out = out.concat(v);
  }
  return out;
}

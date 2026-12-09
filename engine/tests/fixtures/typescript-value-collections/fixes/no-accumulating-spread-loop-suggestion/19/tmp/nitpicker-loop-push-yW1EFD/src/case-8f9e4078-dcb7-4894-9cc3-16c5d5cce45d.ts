type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  let out: string[] = [];
  let i = 0;
  while (i < xs.length) {
    out = [...out, xs[i++].id];
  }
  return out;
}
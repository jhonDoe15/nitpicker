type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  function peek() {
    return out;
  }
  let out: string[] = [];
  for (const x of xs) {
    out = [...out, x.id];
  }
  return peek();
}
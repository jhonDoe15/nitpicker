type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    if (x.n) out = [...out, x.id]; else out = [...out, "-"];
  }
  return out;
}
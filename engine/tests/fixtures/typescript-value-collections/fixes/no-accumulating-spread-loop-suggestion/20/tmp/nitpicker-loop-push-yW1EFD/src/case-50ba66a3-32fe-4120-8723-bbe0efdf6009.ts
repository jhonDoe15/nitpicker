type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  let out: string[] = [];
  do {
    out = [...out, "a"];
  } while (out.length < 3);
  return out;
}
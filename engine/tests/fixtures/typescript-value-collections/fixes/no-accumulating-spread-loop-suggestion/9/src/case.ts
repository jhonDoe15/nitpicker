type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  const item = 1;
  let out: string[] = [];
  for (const x of xs) {
    out = [...out, ...x.tags];
    use(item);
  }
  return out;
}
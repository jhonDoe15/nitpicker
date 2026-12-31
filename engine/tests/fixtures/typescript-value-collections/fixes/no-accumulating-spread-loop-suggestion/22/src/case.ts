type Row = { id: string; n: number; tags: string[] };
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function load(): Promise<string>;
export function f(xs: Row[], existing: string[]) {
  const groups: string[][] = [];
  for (const x of xs) {
    let out: string[] = [];
    for (const tag of x.tags) {
      out = [...out, tag];
    }
    groups.push(out);
  }
  return groups;
}
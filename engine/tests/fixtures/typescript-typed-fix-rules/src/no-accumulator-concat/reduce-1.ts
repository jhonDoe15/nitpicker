type Row = {
  id: string;
  n: number;
  tags: string[];
  one: string;
  maybe?: string[];
  anything: any;
  mixed: string | string[];
  frozen: readonly string[];
  bytes: Uint8Array;
  holes: (string | undefined)[];
  spreadable: { [Symbol.isConcatSpreadable]: boolean; length: number };
  box: { a: number };
  either: string[] | number[];
};
declare const all: string[];
declare function pick<T>(value: T): T;
export const a0 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags), []);
export const a1 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.one), []);
export const a2 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.frozen), []);
export const a3 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.maybe ?? []), []);
export const a4 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat({ id: r.id }), []);
export const a5 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat([r.id, r.one]), []);
export const a6 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.n), []);
export const a7 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags[0]), []);
export const a8 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat((r.n, r.tags)), []);
export const a9 = (rows: Row[]) => rows.reduce((acc, r, i) => acc.concat(r.tags.map((t) => t + i)), []);
export const a10 = (rows: Row[]) => rows.reduce((acc, r) => {
  return acc.concat(r.tags);
}, []);
export const a11 = (rows: Row[]) => rows.reduce(function (acc, r) { return acc.concat(r.tags); }, []);
export const a12 = (rows: Row[]) => rows
  .filter((r) => r.n)
  .reduce((acc, { tags }) => acc.concat(tags), []);
export const a13 = (rows: Row[]) => (rows ?? []).reduce((acc, r) => acc.concat(r.tags), []);
export const a14 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags), []).length;
export const a15 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags), all);
export const a16 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.mixed), []);
export const a17 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.either), []);
export const a18 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags), ['x']);
export const a19 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags), [] as string[]);
export const a20 = (rows: Row[]) => rows.reduce<string[]>((acc, r) => acc.concat(r.tags), []);

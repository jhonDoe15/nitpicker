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
export const a21 = (rows: Row[]) => rows.reduce((acc: string[], r) => acc.concat(r.tags), []);
export const a22 = (rows: Row[]) => rows.reduceRight((acc, r) => acc.concat(r.tags), []);
export const a23 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags, r.one), []);
export const a24 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(), []);
export const a25 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(...r.tags), []);
export const a26 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.anything), []);
export const a27 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(pick(r.tags)), []);
export function g28<T>(rows: Row[], v: T) {
  return rows.reduce((acc, r) => acc.concat(v), []);
}
export const a29 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.bytes), []);
export const a30 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.spreadable), []);
export const a31 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.holes), []);
export const a32 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.box as object), []);
export const a33 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(acc.length ? r.tags : r.one), []);
export const a34 = (rows: Row[]) => rows.reduce((acc, r) => { if (!r.n) return acc; return acc.concat(r.tags); }, []);
export const a35 = (rows: Row[]) => rows.reduce((acc, r) => (r.n ? acc.concat(r.tags) : acc), []);
export const a36 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags).slice(0, 5), []);
export const a37 = (rows: Row[]) => rows.reduce((acc, r) => acc.concat(r.tags /* why */), []);
export const a38 = (rows: Row[]) => rows?.reduce((acc, r) => acc.concat(r.tags), []);
export const a39 = (rows: (Row | undefined)[]) => rows.reduce((acc, r) => acc.concat(r!.tags), []);
export const a40 = (rows: Row[]) => rows.reduce(function (acc, r) { return acc.concat(arguments.length); }, []);

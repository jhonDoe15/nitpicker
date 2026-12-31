export {}; interface Node { id: number }
declare const xs: number[]; declare const ro: readonly number[]; declare const nested: number[][];
declare const maybeList: number[] | undefined; declare const holes: (number | undefined)[];
declare const str: string; declare const bytes: Uint8Array; declare const floats: Float64Array;
declare const either: string | number[]; declare const anything: any; declare const rec: Record<string, number>;
declare const set: Set<number>; declare const maybeSet: Set<number> | undefined; declare const map: Map<string, number>;
declare const objects: Set<Node>; declare const ps: Promise<number>[]; declare const pending: Set<Promise<void>>;
declare function f<T>(items: T[]): T[]; declare function use(value: unknown): void;
declare class Buffer extends Uint8Array {} declare const buf: Buffer; declare const text: string;
declare class List<T> {
  slice(start: number): List<T>; concat(other: List<T>): List<T>;
  [Symbol.iterator](): Iterator<T>;
}
declare const list: List<number>; declare const rest: number[][]; declare const pair: [number, number]; export async function run() { return [1, ...(await Promise.all(ps))].length + [...(await Promise.all(ps))].length; }
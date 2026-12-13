export function dates(a: Date, b: Readonly<Date>, c: URL, d: URLSearchParams, e: Set<number>, f: ReadonlySet<number>, g: ReadonlyMap<string, readonly number[]>): void { void [a, b, c, d, e, f, g]; }
class Map<K, V> { readonly k?: K; readonly v?: V }
export function own(a: Map<string, number>): void { void a; }
export function promises(a: Promise<number>, b: Promise<number[]>, c: RegExp, d: Error, e: WeakMap<object, number>): void { void [a, b, c, d, e]; }
export function prims(a: string, b: 1, c: 'x', d: bigint, e: symbol, f: null, g: undefined, h: never, i: unknown, j: any, k: object, l: {}): void { void [a, b, c, d, e, f, g, h, i, j, k, l]; }
export const x = 1, y = [1], z = { a: 1 } as const, w = Object.freeze({ a: [1] });
export const { p, q } = { p: [1], q: 2 };
export const [r, s] = [[1], 2] as const;
export enum Color { Red, Green }
export function enums(c: Color, cs: readonly Color[]): void { void [c, cs]; }
export function functionsType(f: Function, g: () => void): void { void [f, g]; }

export const sym = Symbol('x');
export interface WithSymbol { readonly [sym]: number[]; readonly [Symbol.iterator]: () => Iterator<number> }
export function symbols(a: WithSymbol, b: Iterable<number>, c: ReadonlyArray<number> & { extra: number }): void { void [a, b, c]; }
export abstract class Base { abstract readonly items: number[]; protected abstract run(input: number[]): void }
export declare function declared(a: number[]): number[];
export namespace NS { export function inside(a: number[]): void { void a; } export const list = [1]; }
export function optional(a?: number[], b: number[] | undefined = undefined): void { void [a, b]; }
export const obj = { method(a: number[]) { return a; }, get g() { return [1]; }, arrow: (b: string[]) => b };
let mutableTop: number[] = [];
var oldStyle = { a: 1 };
export { mutableTop, oldStyle };
export function tpl<const T extends readonly unknown[]>(a: T): T { return a; }
export function idx(a: { [k: string]: number[] }, b: Record<'a' | 'b', readonly number[]>): void { void [a, b]; }

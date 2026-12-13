export function overloaded(a: string): string;
export function overloaded(a: number): number;
export function overloaded(a: string | number) { return a; }
export const arrow = (a: { x: number }, ...rest: number[]) => ({ a, rest });
export const typed = (a: readonly number[] = [], { x, y }: { readonly x: number; readonly y: number[] } = { x: 1, y: [] }): readonly number[] => [...a, x, ...y];
export function guard(value: unknown): value is { x: number } { return typeof value === 'object'; }
export function asserts(value: unknown): asserts value is string[] { void value; }
export function callback(fn: (a: number[]) => void, ctor: new () => object, fnro: (a: readonly number[]) => readonly number[]): void { void [fn, ctor, fnro]; }
export function withProps(fn: { (): void; count: number }, fn2: { (): void; readonly count: number }): void { void [fn, fn2]; }
export function generic<T extends readonly unknown[]>(items: T, [first, second]: readonly [number, number[]]): T { void [first, second]; return items; }
export function inferred(a: number) { return [a]; }
export function inferredRo(a: number) { return [a] as const; }
export function inferredDate() { return new Date(); }
export function* gen(): Generator<number> { yield 1; }
export async function later(): Promise<number[]> { return []; }
export default function (a: number[]) { return a.length; }
export function outer(): void {
  const inner = [1];
  let other: number[] = [];
  function nested(p: number[]): number[] { return p; }
  void [inner, other, nested];
}
export function thisParam(this: { x: number[] }, a: number): void { void a; }

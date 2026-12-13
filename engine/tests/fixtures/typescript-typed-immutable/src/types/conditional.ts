type IsArray<T> = T extends readonly unknown[] ? T : { readonly value: T };
type Flip<T> = T extends string ? number[] : readonly string[];
export function c1(a: IsArray<number>, b: IsArray<number[]>, c: Flip<'x'>, d: Flip<1>): void { void [a, b, c, d]; }
export function c2<T>(a: IsArray<T>, b: Flip<T>): void { void [a, b]; }
type Tree = { readonly value: number; readonly children: readonly Tree[] };
type MTree = { readonly value: number; children: MTree[] };
type Loop = { readonly next: Loop | null; readonly data: number[] };
export function trees(a: Tree, b: MTree, c: Loop): void { void [a, b, c]; }
type Json = string | number | boolean | null | readonly Json[] | { readonly [key: string]: Json };
export function json(value: Json): Json { return value; }
interface Node2<T> { readonly value: T; readonly next?: Node2<T> }
export function linked(a: Node2<number>, b: Node2<number[]>): void { void [a, b]; }
type Inter = { readonly a: number } & { readonly b: string[] };
type Inter2 = { readonly a: number } & { readonly b: readonly string[] };
export function inter(a: Inter, b: Inter2, c: Inter & Readonly<{ c: number }>): void { void [a, b, c]; }
export function keyofs(a: keyof { x: 1 }, b: typeof inter, c: (typeof json)['length']): void { void [a, b, c]; }

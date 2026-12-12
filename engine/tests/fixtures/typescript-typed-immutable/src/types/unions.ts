type Id = string | number;
type Shape = { readonly kind: 'a'; readonly size: number } | { readonly kind: 'b'; radius: number };
export function area(shape: Shape, id: Id): number { return id === 1 ? 0 : shape.kind === 'a' ? shape.size : shape.radius; }
export function lookup(table: Map<string, number> | ReadonlyMap<string, number>, key: string | undefined): number | undefined { return key === undefined ? undefined : table.get(key); }
export function names(list: readonly string[] | string[]): readonly string[] { return list; }
export function either(value: Readonly<{ a: number[] }> | null): void { void value; }
type Deep = { readonly a: { readonly b: { readonly c: readonly number[] } } };
export function deep(value: Deep, other: Readonly<Deep>): Deep { return other ?? value; }
export type Maybe<T> = T | undefined;
export function maybe(value: Maybe<{ a: string }>, other: Maybe<{ readonly a: string }>): void { void value; void other; }

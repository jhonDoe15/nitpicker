type W<T> = { readonly v: T };
type D = W<W<W<W<W<W<W<W<W<W<W<W<W<W<number[]>>>>>>>>>>>>>>;
export function deep(a: D, b: W<W<W<number>>>): void { void [a, b]; }

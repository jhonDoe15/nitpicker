type R<T> = { readonly next: R<T[]> | null; readonly value: T };
export function rec(a: R<number>): void { void a; }

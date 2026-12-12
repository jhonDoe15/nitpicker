interface X { readonly [key: number]: string }
interface C { readonly c: X }
interface D { readonly c: X }
export function f4(p0: D | string[], p1: C): void { return null!; }

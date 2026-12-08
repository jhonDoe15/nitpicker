export function f(a: number[], b: number[]) { return zip(a, b); }
declare function zip<A, B>(a: A[], b: B[]): [A, B][];
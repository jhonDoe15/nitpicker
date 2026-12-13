export function f(a: string[], b = [1], ...c: number[]) {}
export function g({ x }: { x: number[] }, [y]: number[][], { z } = { z: 1 }): (readonly string[]) { return []; }
const [p, q]: number[][] = [];
const { r, ...s }: { r: number[]; t: number } = { r: [], t: 1 };
class K { a: string[] = []; b = 1; constructor(readonly c: number[], public d = [1]) {} m(x: Date): void {} }
type F = (a: number[]) => void;
interface I { m(a: number[]): string[]; (b: Set<number>): void; new (c: Map<string, string>): I }
declare function h(x: number[]): void;
abstract class A { abstract m(x: number[]): void }

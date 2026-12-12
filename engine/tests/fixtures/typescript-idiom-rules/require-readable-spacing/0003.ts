function f(a: string): string;
function f(a: number): number;
function f(a: unknown) {
  return a;
}
class C { constructor() {} m() { return [1]; } get g() { return 1; } set s(v: number) {} static async *gen() {} }
const o = { m() { return [1]; }, f: function () { return 1; }, a: () => [2] };
abstract class A { abstract m(): void; o(x: number): void; o(x: any) {} }
export default function () { return [1]; }

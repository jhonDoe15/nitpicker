export function run1(n: number, x: number, a: boolean, b: boolean) { if ((a && b) || (a && !b)) { return 1; } return 0; }
export function run2(n: number, x: number, a: boolean, b: boolean) { if ((b && a) || (n > 3 && b) || (!(n > 3) && a)) { return 1; } return 0; }
export function run3(n: number, x: number, a: boolean, b: boolean) { if (!((a && b) || (a && !b))) { return 1; } return 0; }
export function run4(n: number, x: number, a: boolean, b: boolean) { return n > 3 && n > 5; }
export function run5(n: number, x: number, a: boolean, b: boolean) { return n > 5 || n > 3; }
export function run6(n: number, x: number, a: boolean, b: boolean) { return (x >= 0 && x < 10) || (x >= 10 && x < 20); }
export function run7(n: number, x: number, a: boolean, b: boolean) { return !(n > 3 && n > 5); }
export function run8(n: number, x: number, a: boolean, b: boolean) { return n > 3 && a && n > 5; }
export function run9(n: number, x: string, a: boolean) { if ((x === 'a  b' && a) || (x === 'a  b' && !a)) { return 1; } return 0; }
export function run10(n: number, x: number, a: boolean, b: boolean) { if (((a as boolean) && b) || (a && !b)) { return 1; } return 0; }
export function run11(n: number, x: number, a: boolean, b: boolean) { if ((a && b) || /* other */ (a && !b)) { return 1; } return 0; }
declare function g(): boolean;
declare const u: any;
export function run12(n: number, x: number, a: boolean, b: boolean) { if ((g() && a) || (g() && !a)) { return 1; } return 0; }
export function run13(n: number, x: number, a: boolean, b: boolean) { if (u !== null && u.n > 1 && u.n > 0 && u.n > -1) { return 1; } return 0; }

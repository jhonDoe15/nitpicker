function isBig(n: number): boolean { return n > 5; }
function isSmallish(n: number): boolean { return n > 3; }
const hasItems = (list: readonly number[]): boolean => list.length > 0;
export function p1(n: number) { return isSmallish(n) && isBig(n); }
export function p2(n: number) { return n > 3 && isBig(n); }
export function p3(list: number[]) { return hasItems(list) && list.length > 2; }
export function p4(n: number, a: boolean) { return (isBig(n) && a) || (isBig(n) && !a); }
export function p5(s: string) { return s.startsWith('a') && s.length > 3 && s.startsWith('a'); }
export function p6(s: string) { return s.trim().length > 3 && s.trim().length > 5; }
export function p7(map: Map<string, number>) { return map.size > 3 && map.size > 5; }
export function p8(list: number[]) { return list.indexOf(1) > 3 && list.indexOf(1) > 5; }
export function p9() { return Math.random() > 0.3 && Math.random() > 0.5; }
export function p10(d: Date) { return d.getTime() > 3 && d.getTime() > 5; }
export class K { n = 0; m(): boolean { return this.n > 3 && this.n > 5; } get g(): number { return this.n; } k(): boolean { return this.g > 3 && this.g > 5; } }

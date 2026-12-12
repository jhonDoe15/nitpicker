declare function h(): boolean;
declare function num(): number;
declare const o: { a?: { b: number }; c: boolean; d: string; list: number[] };
export function v1(a: boolean, b: boolean) { const x = (a && b) || (a && !b); return x; }
export function v2(a: string, b: string) { const x = (a && b) || (a && !b); return x; }
export function v3(a: number, b: boolean) { return (a && b) || (a && !b); }
export function v4(a: boolean | undefined, b: boolean) { return (a && b) || (a && !b); }
export function v5(a: boolean, b: boolean) { while ((a && b) || (a && !b)) { a = !a; } }
export function v6(a: boolean, b: boolean) { do { a = !a; } while ((a && b) || (a && !b)); }
export function v7(a: boolean, b: boolean) { for (; (a && b) || (a && !b);) { a = !a; } }
export function v8(a: boolean, b: boolean) { return (a && b) || (a && !b) ? 1 : 2; }
export function v9(a: boolean, b: boolean) { return [(a && b) || (a && !b)]; }
export function v10(n: number) { return n > 3 &&
    n > 5; }
export function v11(n: number) { return n > 3 && n / 2 > 5 && n > 5; }
export function v12(n: number) { return n > 3 && n % 2 > 0 && n > 5; }
export function v13() { return num() > 3 && num() > 5; }
export function v14() { return Math.abs(-1) > 3 && Math.abs(-1) > 5; }
export function v15() { return o.a !== undefined && o.a.b > 3 && o.a.b > 5; }
export function v16() { return o.a?.b !== undefined && o.a.b > 3 && o.a.b > 5; }
export function v17() { return o.c && o.d.length > 3 && o.d.length > 5; }
export function v18() { return typeof o.d === 'string' && o.d.length > 3 && o.d.length > 5; }
export function v19(s: string, t: string) { return s > t && s > t; }
export function v20(s: string, t: string) { return (s < t && s === 'a') || (s < t && s !== 'a'); }
export function v21(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean, f: boolean, g2: boolean) { return (a && b) || (a && !b) || c || d || e || f || g2; }
export function v22(a: boolean, b: boolean, c: boolean, d: boolean) { return (a && b && c) || (a && b && !c) || (a && !b && d) || (a && !b && !d); }
export function v23(p: boolean, q: boolean, r: boolean, s: boolean, t: boolean, w: boolean, z: boolean) { return (p && q) || (p && !q) || (r && s && t && w && z && p); }
export function v24(a: boolean, b: boolean) { return !(!(a && b) && !(a && !b)); }
export function v25(a: boolean, b: boolean) { return h() && ((a && b) || (a && !b)); }
export function v26(n: number, a: boolean) { return a ? n > 3 && n > 5 : false; }
export function v27(n: number, a: boolean) { return (n > 3 && n > 5) ?? a; }
export function v28(list: number[]) { return list.length > 0 && list[0] > 3 && list[0] > 5; }
export function v29(list: number[], i: number) { return list[i] > 3 && i < list.length && list[i] > 5; }
export function v30(n: number) { return n === 1 || n === 2 || n === 1; }
export function v31(n: number) { return n === 1 || n !== 1; }
export function v32(n: number, m: number) { return n > m && m > 2 && n > 2; }
export function v33(n: number, m: number) { return n * m > 4 && n * m > 2; }
export function v34(n: number) { return n + 1 > 4 && n > 2; }
export function v35(a: boolean, b: boolean) { return (a || b) && (a || !b); }
export function v36(a: boolean, b: boolean, c: boolean) { return (a && b) || (b && c) || (a && c) || (a && b && c); }
export function v37(n: number) { return (n > 1 && n < 9) || (n >= 9 && n < 20) || n === 20; }
export function v38(x: unknown) { return typeof x === 'number' && x > 3 && x > 5; }
export function v39(x: number | null) { return x !== null && x > 3 && x > 5; }
export function v40(x: number | null) { return x != null && (x > 3 || x > 5); }
export function v41(a: boolean, b: boolean) { return ((a && b) || (a && !b)) satisfies boolean; }
export function v42(a: boolean, b: boolean) { return ((a && b) || (a && !b)) as boolean; }
export function v43(a: boolean, b: boolean) { return ((a && b) || (a && !b))!; }
export function v44(a: boolean, b: boolean) { const f = () => (a && b) || (a && !b); return f; }
export function v45(a: boolean, b: boolean) { return (a && b) || (a && !b) || [1].some((y) => y > 3 && y > 5); }
export function v46(a: boolean, b: boolean) { return (a && b)  ||  (a  &&  !b); }
export function v47(a: boolean, b: boolean) { return (a && b) ||(a && !b); }
export function v48(n: bigint) { return n > 3n && n > 5n; }
export function v49(n: number) { return n > 0x3 && n > 5e0; }
export function v50(n: number) { return -n > 3 && -n > 5; }
export function v51(a: boolean, b: boolean) { return !a && !(a || b) ; }
export function v52(a: boolean, b: boolean) { return (a = b) && b; }

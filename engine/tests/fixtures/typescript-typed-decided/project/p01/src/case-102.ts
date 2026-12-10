declare function load(): void;
declare function pick(): number;
export function f(xs: readonly string[] | undefined, t: [number, number], u: Uint8Array, set: ReadonlySet<string>) { if (xs && xs.length < 0) return 1; if (t.length < 0) return 2; if (u.length < 0) return 3; if (set.size < 0) return 4; if (xs?.length === -1) return 5; return 0; }

declare function load(): void;
declare function pick(): number;
export function f(xs: number[], s: string, m: Map<string, number>) { if (xs.length < 0) return 1; if (s.length >= 0) return 2; if (m.size < 0) return 3; if (xs.indexOf(1) < -1) return 4; if (s.search("a") >= -1) return 5; return 0; }

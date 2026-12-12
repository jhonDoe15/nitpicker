declare function load(): void;
declare function pick(): number;
export function f(s: string, t: string) { let k = "a"; if (k === "b") return 1; k = s; if (k === t) return 2; const u = t; if (u === t) return 3; let b = true; if (!b) return 4; return 0; }

declare function load(): void;
declare function pick(): number;
export function f(xs: number[], n: number) { if (n > 5) { for (const x of xs) { if (n > 4) return x; load(); } } for (const k in xs) { if (k === "a") return 1; } return 0; }

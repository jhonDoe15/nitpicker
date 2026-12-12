declare function load(): void;
declare function pick(): number;
export function f(o: { get v(): number; w: number }, r: Record<string, number>) { if (o.v > 1) { if (o.v > 0) return 1; } if (o.w > 1) { if (o.w > 0) return 2; } if (r.k > 1) { if (r.k > 0) return 3; } if (r["k"] > 1) { if (r["k"] > 0) return 4; } return 0; }

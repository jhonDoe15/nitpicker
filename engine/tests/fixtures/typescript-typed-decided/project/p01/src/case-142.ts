declare function load(): void;
declare function pick(): number;
export function f(v: { a?: number }) { if (v.a !== undefined && v.a > 1) { if (v.a > 0) return 1; } if (v?.a && v.a > 2) { return v.a > 1; } return 0; }

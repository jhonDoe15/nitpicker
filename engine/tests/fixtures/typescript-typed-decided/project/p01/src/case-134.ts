declare function load(): void;
declare function pick(): number;
export function f(xs: number[]) { if (xs.length === 0) return 0; if (xs.length > 0) return 1; if (xs.length < 1) return 2; return 3; }

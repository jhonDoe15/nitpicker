declare function load(): void;
declare function pick(): number;
export function f(xs: string[], s: string) { if (xs.indexOf(s) >= 0) { if (xs.indexOf(s) < -1) return 1; } if (s.length > 2) { if (s.length > 1) return 2; xs.push(s); if (s.length > 1) return 3; } return 0; }

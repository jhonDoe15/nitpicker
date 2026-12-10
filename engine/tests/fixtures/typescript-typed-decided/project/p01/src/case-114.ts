declare function load(): void;
declare function pick(): number;
export function f(n: number) { let m = n; if (m > 1) { const h = () => m > 0; m = 0; return h; } return 0; }

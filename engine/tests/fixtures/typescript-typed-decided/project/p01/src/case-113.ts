declare function load(): void;
declare function pick(): number;
export function f(n: number) { const g = () => n > 1; if (n > 1) { const h = () => n > 0 ? 1 : 2; return h; } return g; }

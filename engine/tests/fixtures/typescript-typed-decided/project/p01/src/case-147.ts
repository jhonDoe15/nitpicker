declare function load(): void;
declare function pick(): number;
export function f(a: boolean, b: boolean, c: boolean) { if (a && b) { if (a || c) return 1; } if (a ? b : c) { if (a && !b) return 2; } return 0; }

declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { return `${n > 0}`; } if (n > 2) { return { a: n > 1, [n > 1 ? "x" : "y"]: 1 }; } return 0; }

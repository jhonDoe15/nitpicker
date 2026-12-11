declare function load(): void;
declare function pick(): number;
export function f(x: number | string, y: number) { if (typeof x === "number" && x > 1) { if (x > 0) return 1; } if (y > 1) { if (y as number > 0) return 2; if (y! > 0) return 3; } return 0; }

declare function load(): void;
declare function pick(): number;
function isBig(n: number) { return n > 10; }
const isHuge = (n: number) => isBig(n) && n > 100;
export function f(n: number) { if (isHuge(n)) { if (isBig(n)) return 1; if (n > 5) return 2; } if (!isBig(n)) { if (n > 20) return 3; } return 0; }

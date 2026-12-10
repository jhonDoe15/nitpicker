declare function load(): void;
declare function pick(): number;
let limit = 3;
export function setLimit(n: number) { limit = n; }
function over(n: number) { return n > limit; }
export function f(n: number) { if (over(n)) { if (n > limit) return 1; load(); if (n > limit) return 2; } return 0; }

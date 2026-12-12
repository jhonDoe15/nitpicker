declare function load(): void;
declare function pick(): number;
export const f = (n: number) => n > 1 ? (n > 0 ? 1 : 2) : n > 1 ? 3 : 4;
export const g = (n: number) => n > 1 && n > 0;
export const h = function (n: number) { if (n > 1) return n > 0; return false; };

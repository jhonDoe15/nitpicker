declare function load(): void;
declare function pick(): number;
export function f(n: bigint, m: number) { if (n > 1n) { if (n > 0n) return 1; } if (m > 0x10) { if (m > 1e1) return 2; } if (m > 1.5) { if (m > 1) return 3; } return 0; }

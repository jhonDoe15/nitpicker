declare function load(): void;
declare function pick(): number;
export function f(n: number) { try { if (n > 1) return 1; } catch (e) { if (n > 1) return 2; } finally { if (n > 0) load(); } label: { if (n > 2) break label; if (n > 3) return 3; } return 0; }

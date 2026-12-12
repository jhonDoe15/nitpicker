declare function g(): void; export function f(e: boolean) { if (!e) return 0; try { g(); } catch (e) { if (!e) return 1; } return 2; }

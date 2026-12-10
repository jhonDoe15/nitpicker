declare function go(): void; export function n() { let x = 5; const o = { get v() { x = 9; return 1; } }; o.v; if (x === 5) { go(); } }

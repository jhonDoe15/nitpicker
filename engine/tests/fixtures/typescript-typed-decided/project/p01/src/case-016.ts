declare function go(): void; export function m(x: { n: number }) { const f = () => x.n; if (f() > 1) { return; } if (f() > 2) { go(); } }

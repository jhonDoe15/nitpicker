declare function go(): void; export function a(x: { get a(): number }) { if (x.a > 1) { return; } if (x.a > 2) { go(); } }

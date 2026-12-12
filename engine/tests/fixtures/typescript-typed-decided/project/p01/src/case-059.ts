declare function run(f: () => number): void; export function f(n: number) { if (n > 5) { run(() => { if (n > 3) { return 1; } return 0; }); } }

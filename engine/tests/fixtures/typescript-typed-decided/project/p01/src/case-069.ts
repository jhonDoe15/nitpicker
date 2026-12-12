declare function bump(): void; let shared = 0; export function f() { shared = 0; bump(); return shared === 0 ? 1 : 2; }

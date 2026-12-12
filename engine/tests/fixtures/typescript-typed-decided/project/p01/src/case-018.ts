declare function go(): void; export function p(key: string, x: number) { if ({ [key]: x }[key] > 1) { return; } go(); }

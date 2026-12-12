declare function go(): void; export function k(key: string, x: number) { const chosen = { [key]: x }[key]; if (chosen === undefined) { return; } if (chosen > 2) { go(); } }

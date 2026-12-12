export function f(enabled: boolean) { const id = createId(); if (!enabled) return ""; return id; }
declare function createId(): string;
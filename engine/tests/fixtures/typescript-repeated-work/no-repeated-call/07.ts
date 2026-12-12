export function f(key: string) { const found = lookup(key); return found !== undefined && found.enabled; }
declare function lookup(key: string): { enabled: boolean } | undefined;
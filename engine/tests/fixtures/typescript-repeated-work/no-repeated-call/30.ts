export function f(key: string) { if (lookup(key)) { return lookup(key)?.enabled; } return false; }
declare function lookup(key: string): { enabled: boolean } | undefined;
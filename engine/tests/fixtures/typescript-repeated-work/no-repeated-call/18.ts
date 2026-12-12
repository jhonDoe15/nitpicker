export function f(key: string) { return lookup(key) ?? lookup(key.toLowerCase()); }
declare function lookup(key: string): { enabled: boolean } | undefined;
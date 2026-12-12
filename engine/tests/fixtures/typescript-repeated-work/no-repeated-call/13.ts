export function f(key: string, other: string) { return lookup(key) !== undefined && lookup(other)?.enabled; }
declare function lookup(key: string): { enabled: boolean } | undefined;
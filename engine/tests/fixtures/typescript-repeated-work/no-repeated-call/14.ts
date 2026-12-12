export function f(keys: string[]) { return lookup(keys.shift() ?? "") !== undefined && lookup(keys.shift() ?? "")?.enabled; }
declare function lookup(key: string): { enabled: boolean } | undefined;
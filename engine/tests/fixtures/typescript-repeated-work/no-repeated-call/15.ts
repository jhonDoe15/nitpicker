export function f(key: string) { return lookup(key) !== undefined && audit() && lookup(key)?.enabled; }
declare function lookup(key: string): { enabled: boolean } | undefined;
declare function audit(): boolean;
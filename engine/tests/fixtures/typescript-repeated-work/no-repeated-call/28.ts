export function f(key: string) { return lookup(key) !== undefined && lookup(key)!.enabled; }
declare function lookup(key: string): { enabled: boolean } | undefined;
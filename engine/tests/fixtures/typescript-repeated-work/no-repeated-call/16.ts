export function f(key: string) { return lookup(key) !== undefined && use(audit(), lookup(key)); }
declare function lookup(key: string): { enabled: boolean } | undefined;
declare function audit(): boolean; declare function use(a: unknown, b: unknown): boolean;
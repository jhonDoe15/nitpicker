export function f(key: string) { if (lookup(key)) { audit(); return lookup(key); } return undefined; }
declare function lookup(key: string): { enabled: boolean } | undefined;
declare function audit(): void;
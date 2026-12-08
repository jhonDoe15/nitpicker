const BASE = "https://example.com/api";
export function f(paths: string[]) { return paths.map((path) => new URL(BASE).origin + "/" + path); }
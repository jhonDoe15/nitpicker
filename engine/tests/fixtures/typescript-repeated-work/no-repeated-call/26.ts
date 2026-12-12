export function f(path: string) { return basename(path) !== "" && basename(path).startsWith("a"); }
declare function basename(path: string): string;
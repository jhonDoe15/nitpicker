export function f(node: object) { return resolve(node).isPresent() ? resolve(node).get() : undefined; }
declare function resolve(node: object): { isPresent(): boolean; get(): string };
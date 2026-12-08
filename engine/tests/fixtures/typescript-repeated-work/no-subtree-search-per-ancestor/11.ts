export function f(start: N | undefined) { for (let at = start; at; at = at.parent) { register(function visit() { return at?.children.find((child) => child.name === "x"); }); } }
declare function register(fn: () => unknown): void;
type N = { name: string; parent?: N; children: N[] };
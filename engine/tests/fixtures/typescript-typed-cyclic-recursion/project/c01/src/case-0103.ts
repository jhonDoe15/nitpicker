import type { Route, Shape } from './store';
export function f(n: { edges: { edges: never[] }[] }): number { return n.edges.some((x) => f(x) > 0) ? 1 : 0; }

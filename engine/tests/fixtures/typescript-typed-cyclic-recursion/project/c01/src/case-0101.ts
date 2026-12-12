import type { Route, Shape } from './store';
export function f(n: { edges: string[] }): number { return n.edges.some((x) => f(x as any) > 0) ? 1 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { const { deps: edges } = route; return edges.map((d) => f(d)).length; }

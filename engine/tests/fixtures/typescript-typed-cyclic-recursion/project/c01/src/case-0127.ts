import type { Route, Shape } from './store';
export function f(route: Route): number { interface Q extends Map<string, number> { x: 1 } return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

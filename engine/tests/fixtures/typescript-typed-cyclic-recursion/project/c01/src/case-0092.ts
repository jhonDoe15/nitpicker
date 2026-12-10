import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.find((x) => f(x) > 0) ? 1 : 0; }
export function g(route: Route): number { route.deps.forEach((x) => g(x)); return 0; }

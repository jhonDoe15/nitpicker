import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }
export function f2(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

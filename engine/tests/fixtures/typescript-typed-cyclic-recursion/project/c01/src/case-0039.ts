import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }
export function g(stackRoute: Route): number { return stackRoute.deps.some((x) => g(x) > 0) ? 1 : 0; }

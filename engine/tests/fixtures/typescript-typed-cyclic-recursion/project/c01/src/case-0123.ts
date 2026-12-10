import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }
export function F(route: Route): number { return route.deps.some((x) => F(x) > 0) ? 1 : 0; }

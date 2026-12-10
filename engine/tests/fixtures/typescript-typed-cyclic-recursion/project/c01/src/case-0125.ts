import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }
export function g(route: Route): number { const f = (r: Route) => r.deps.length; return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

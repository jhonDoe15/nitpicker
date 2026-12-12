import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x satisfies Route) > 0) ? 1 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.filter(Boolean).some((x) => f(x) > 0) ? 1 : 0; }

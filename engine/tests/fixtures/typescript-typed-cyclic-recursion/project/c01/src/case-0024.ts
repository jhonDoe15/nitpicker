import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((dep) => (f)(dep) > 0) ? 1 : 0; }

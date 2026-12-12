import type { Route, Shape } from './store';
export function f(route: Route): Map<string, number> | number { return route.deps.some((x) => f(x)) ? 1 : 0; }

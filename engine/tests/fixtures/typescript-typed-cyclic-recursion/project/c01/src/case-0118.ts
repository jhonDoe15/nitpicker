import type { Route, Shape } from './store';
export function f(route: Route): boolean { return route.deps.some((x) => f(x)) && route.deps.some((x) => f(x)); }

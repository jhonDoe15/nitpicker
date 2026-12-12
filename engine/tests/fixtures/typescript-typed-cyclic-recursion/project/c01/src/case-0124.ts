import type { Route, Shape } from './store';
declare function g(route: Route): number;
export function f(route: Route): number { return route.deps.some((x) => f(x) > g(x)) ? 1 : 0; }

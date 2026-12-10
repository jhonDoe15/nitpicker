import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some(function (x) { return f(x) > 0; }) ? 1 : 0; }

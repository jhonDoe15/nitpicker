import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some(function g(x): boolean { return f(x) > 0 && g(x); }) ? 1 : 0; }

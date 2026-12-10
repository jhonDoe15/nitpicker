import type { Route, Shape } from './store';
export function f(route: Route): boolean { return route.deps.some((_, i) => f(route.deps[i]!)); }

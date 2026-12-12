import type { Route, Shape } from './store';
export function f(route: Route): number { const level = 0; return route.deps.some((x) => f(x) > level) ? 1 : 0; }

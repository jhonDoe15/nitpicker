import type { Route, Shape } from './store';
export function f(route: Route, m?: Map<string, number>): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

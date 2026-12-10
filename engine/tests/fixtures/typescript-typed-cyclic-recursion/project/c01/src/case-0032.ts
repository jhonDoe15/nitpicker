import type { Route, Shape } from './store';
export function f(route: Route, n: number): number { return route.deps.reduce((a, d) => a + f(d, n), 0); }

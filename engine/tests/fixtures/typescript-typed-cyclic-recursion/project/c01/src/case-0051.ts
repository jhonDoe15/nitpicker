import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.map((x) => x).some((x) => f(x) > 0) ? 1 : 0; }

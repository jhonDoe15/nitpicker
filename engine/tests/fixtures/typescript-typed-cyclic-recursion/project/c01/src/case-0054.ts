import type { Route, Shape } from './store';
export function f(route: Route): number { const f2 = f; return route.deps.some((x) => f2(x) > 0) ? 1 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => \u0066(x) > 0) ? 1 : 0; }

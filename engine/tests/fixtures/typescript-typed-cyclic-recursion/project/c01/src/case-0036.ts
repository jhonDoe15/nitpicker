import type { Route, Shape } from './store';
export function f(route: Route | undefined): number { return route ? route.deps.some((x) => f(x) > 0) ? 1 : 0 : 0; }

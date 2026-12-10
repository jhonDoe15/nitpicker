import type { Route, Shape } from './store';
export function f(route: Route): number { const w = new WeakSet(); return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

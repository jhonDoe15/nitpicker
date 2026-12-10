import type { Route, Shape } from './store';
export function f(this: unknown, route: Route): number { return route.deps.some((x) => f.call(this, x) > 0) ? 1 : 0; }

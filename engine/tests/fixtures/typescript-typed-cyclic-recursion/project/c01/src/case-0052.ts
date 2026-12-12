import type { Route, Shape } from './store';
export function f(route: Route): number { return [route].some((r) => r.deps.some((x) => f(x) > 0)) ? 1 : 0; }

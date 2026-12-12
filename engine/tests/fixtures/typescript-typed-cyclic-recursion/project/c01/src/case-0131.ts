import type { Route, Shape } from './store';
export function f(route: Route, w?: Array<Set<string>>): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

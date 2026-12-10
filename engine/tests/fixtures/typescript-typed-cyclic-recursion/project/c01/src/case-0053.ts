import type { Route, Shape } from './store';
export function f(route: Route): number { function inner(r: Route): number { return r.deps.some((x) => inner(x) > 0) ? 1 : 0; } return inner(route) + f(route.deps[0]!); }

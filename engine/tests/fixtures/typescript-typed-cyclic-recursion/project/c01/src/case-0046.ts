import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? f(route.deps[0]!) : f(route.parent!.deps[1]!); }

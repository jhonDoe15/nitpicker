import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(route.deps.at(0)!) > 0) ? 1 : 0; }

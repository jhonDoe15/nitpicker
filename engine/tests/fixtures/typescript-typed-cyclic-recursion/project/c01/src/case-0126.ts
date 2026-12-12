import type { Route, Shape } from './store';
type Visits = Set<string>;
export function f(route: Route, v?: Visits): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): boolean { return route.deps.flatMap((x) => [x]).some((x) => f(x)); }

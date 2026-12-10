import type { Route, Shape } from './store';
export function f(route: Route): number { route.deps.every((x) => f(x) > 0); route.deps.filter((x) => f(x) > 0); return route.deps.map((x) => f(x)).length; }

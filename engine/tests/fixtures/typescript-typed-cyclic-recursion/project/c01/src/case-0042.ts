import type { Route, Shape } from './store';
export const f = function walkStack(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; };

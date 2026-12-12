import type { Route, Shape } from './store';
export var f = (route: Route): number => route.deps.some((x) => f(x) > 0) ? 1 : 0;

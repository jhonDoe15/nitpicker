import type { Route, Shape } from './store';
export let f = (route: Route): number => route.deps.some((x) => f(x) > 0) ? 1 : 0;

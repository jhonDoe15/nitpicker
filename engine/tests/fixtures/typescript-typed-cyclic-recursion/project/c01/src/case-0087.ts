import type { Route, Shape } from './store';
export const f = <T extends Route>(route: T): number => route.deps.some((x) => f(x) > 0) ? 1 : 0;

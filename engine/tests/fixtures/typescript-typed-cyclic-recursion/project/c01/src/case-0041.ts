import type { Route, Shape } from './store';
export const walkStack = (route: Route): number => route.deps.some((x) => walkStack(x) > 0) ? 1 : 0;

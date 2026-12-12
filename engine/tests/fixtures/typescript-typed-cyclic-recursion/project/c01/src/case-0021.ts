import type { Route, Shape } from './store';
export const f = (route: Route): number => (f(route.deps[0]!));

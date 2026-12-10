import type { Route, Shape } from './store';
export const path = (route: Route): string[] => route.deps.flatMap((dep) => path(dep));

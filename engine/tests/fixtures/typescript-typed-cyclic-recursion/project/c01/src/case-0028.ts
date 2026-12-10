import type { Route, Shape } from './store';
export const o = { walk(route: Route): number { return route.deps.some((dep) => o.walk(dep) > 0) ? 1 : 0; } };

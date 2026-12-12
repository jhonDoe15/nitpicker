import type { Route, Shape } from './store';
export function walkStack(route: Route): number { return route.deps.some((x) => walkStack(x) > 0) ? 1 : 0; }

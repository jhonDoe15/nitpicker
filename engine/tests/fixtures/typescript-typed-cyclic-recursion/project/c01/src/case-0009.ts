import type { Route, Shape } from './store';
export function path(route: Route): string[] { return route.parent ? [route.id, ...path(route.parent)] : [route.id]; }

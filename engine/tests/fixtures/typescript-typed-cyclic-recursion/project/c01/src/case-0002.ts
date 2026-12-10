import type { Route, Shape } from './store';
export function path(route: Route, depth = 0): string[] { if (depth > 50) return []; return route.parent ? [route.id, ...path(route.parent, depth + 1)] : [route.id]; }

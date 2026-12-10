import type { Route, Shape } from './store';
export function path(route: Route): string[] { return [route.id, ...path({ id: "x" })]; }

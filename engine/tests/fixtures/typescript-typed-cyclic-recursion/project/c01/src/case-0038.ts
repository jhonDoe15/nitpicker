import type { Route, Shape } from './store';
export function f(...routes: Route[]): number { return routes.length ? f(...routes[0]!.deps) : 0; }

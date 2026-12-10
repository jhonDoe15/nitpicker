import type { Route, Shape } from './store';
export function f(route: Route, visited: Set<Route>): number { return route.parent && !visited.has(route.parent) ? f(route.parent, visited) : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { return route.parent ? g(route.parent) : 0; }
function g(route: Route): number { return route.id.length; }

import type { Route, Shape } from './store';
export default function (route: Route): number { return route.deps.length; }
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

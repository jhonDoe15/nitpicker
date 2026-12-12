import type { Route, Shape } from './store';
export function f(route: Route): number { const label = "é😀"; return route.deps.some((x) => f(x) > label.length) ? 1 : 0; }

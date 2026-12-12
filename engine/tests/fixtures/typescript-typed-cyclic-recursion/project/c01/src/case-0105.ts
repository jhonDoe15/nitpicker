import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => { const y = x; return f(y) > 0; }) ? 1 : 0; }

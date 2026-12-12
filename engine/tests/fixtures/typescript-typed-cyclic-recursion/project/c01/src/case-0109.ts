import type { Route, Shape } from './store';
export function f(route: Route): number { let x; for (x of route.deps) f(x); return 0; }

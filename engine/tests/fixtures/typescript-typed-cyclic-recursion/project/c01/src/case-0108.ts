import type { Route, Shape } from './store';
export function f(route: Route): number { for (let x of route.deps) f(x); return 0; }

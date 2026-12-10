import type { Route, Shape } from './store';
export function f(route: Route): number { for (const [, x] of route.deps.entries()) f(x); return 0; }

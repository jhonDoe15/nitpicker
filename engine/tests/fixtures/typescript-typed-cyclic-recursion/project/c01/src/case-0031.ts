import type { Route, Shape } from './store';
export function f(route: Route): number { let n = 0; for (const d of route.deps) n += f(d); for (const d of route.deps) n += f(d); return n; }

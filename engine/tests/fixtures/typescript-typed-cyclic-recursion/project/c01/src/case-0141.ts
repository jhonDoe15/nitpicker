import type { Route, Shape } from './store';
export function f(route: Route): number { { const f = (r: Route): number => r.deps.some((x) => f(x) > 0) ? 1 : 0; return f(route); } }

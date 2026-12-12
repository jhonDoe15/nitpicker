import type { Route, Shape } from './store';
export function f(route: Route): number { const a = route.deps; const b = a; const c = b; const d = c; return d.some((x) => f(x) > 0) ? 1 : 0; }

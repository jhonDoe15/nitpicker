import type { Route, Shape } from './store';
export function f(route: Route): number { const a = route.deps; const b = a; const c = b; const d = c; const e = d; const g = e; return g.some((x) => f(x) > 0) ? 1 : 0; }

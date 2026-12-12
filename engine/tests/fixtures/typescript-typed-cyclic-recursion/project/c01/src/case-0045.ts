import type { Route, Shape } from './store';
export function f(route: Route): number { const m: ReadonlyMap<string, number> = new Map(); return route.deps.some((x) => f(x) > m.size) ? 1 : 0; }

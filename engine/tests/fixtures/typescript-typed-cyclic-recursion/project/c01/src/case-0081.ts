import type { Route, Shape } from './store';
export function f(route: Route): number { return f((route.deps[0] ?? route)); }

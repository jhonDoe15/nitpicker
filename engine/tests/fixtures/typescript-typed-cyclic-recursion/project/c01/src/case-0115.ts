import type { Route, Shape } from './store';
export function f(route: Route, i = 0): boolean { return f(route.deps[i]!, i); }

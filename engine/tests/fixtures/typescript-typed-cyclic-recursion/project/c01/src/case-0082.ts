import type { Route, Shape } from './store';
export function f(route: Route): number { const { deps: [first] } = route; return first ? f(first) : 0; }

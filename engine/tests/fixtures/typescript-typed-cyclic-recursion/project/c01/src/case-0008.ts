import type { Route, Shape } from './store';
const seen = new WeakSet<object>();
export function f(route: Route): number { if (seen.has(route)) return 0; seen.add(route); return route.parent ? f(route.parent) : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { return route.deps.some((x) => f(x) > 0) ? (null as unknown as WeakMap<object, number>).has(x) ? 1 : 0 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route, w?: globalThis.WeakMap<object, number>): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

import type { Route, Shape } from './store';
export function f(route: Route): number { const { deps } = route; return deps.map((d) => f(d)).length; }

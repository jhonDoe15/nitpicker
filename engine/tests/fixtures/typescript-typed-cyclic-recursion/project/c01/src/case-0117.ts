import type { Route, Shape } from './store';
export function f(dependencies: Route[]): boolean { return dependencies.some((x) => f(x.deps)); }

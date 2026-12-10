import type { Route, Shape } from './store';
export function f(route: Route): number {
  // the deps can cycle
  return route.deps
    .some((x) =>
      f(x) > 0) ? 1 : 0;
}

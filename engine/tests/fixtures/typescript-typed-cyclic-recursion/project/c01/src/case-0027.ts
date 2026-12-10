import type { Route, Shape } from './store';
export const o = { walk(route: Route): number { return route.deps.some((dep) => this.walk(dep) > 0) ? 1 : 0; } };

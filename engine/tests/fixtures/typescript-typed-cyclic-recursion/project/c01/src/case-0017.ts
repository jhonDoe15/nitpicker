import type { Route, Shape } from './store';
export function root(route: Route): number { const deps = route.deps; return deps.some((dep) => root(dep)) ? 1 : 0; }

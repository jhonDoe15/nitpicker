import type { Route, Shape } from './store';
export function f(route: Route): number { const imports = route.deps; return imports.some((x) => f(x) > 0) ? 1 : 0; }

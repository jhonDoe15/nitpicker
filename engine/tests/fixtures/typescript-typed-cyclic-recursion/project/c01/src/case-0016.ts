import type { Route, Shape } from './store';
export function count(route: Route): number { for (const dep of route.deps) { if (count(dep)) return 1; } return 0; }

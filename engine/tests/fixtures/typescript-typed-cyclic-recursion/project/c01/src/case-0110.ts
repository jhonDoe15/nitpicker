import type { Route, Shape } from './store';
export function f(route: Route): number { try { return 0; } catch (deps) { return f(deps as Route); } }

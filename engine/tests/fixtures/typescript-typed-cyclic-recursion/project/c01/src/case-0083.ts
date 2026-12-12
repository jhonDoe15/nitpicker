import type { Route, Shape } from './store';
export function f({ deps }: Route): number { return deps.some((x) => f(x) > 0) ? 1 : 0; }

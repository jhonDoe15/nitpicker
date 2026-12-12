import type { Route, Shape } from './store';
export function f(shape: Shape): number { return shape.types.some((x) => f(x) > 0) ? 1 : 0; }

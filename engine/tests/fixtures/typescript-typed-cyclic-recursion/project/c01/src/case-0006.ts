import type { Route, Shape } from './store';
export function f(value: any): number { return value.parent ? f(value.parent) : 0; }

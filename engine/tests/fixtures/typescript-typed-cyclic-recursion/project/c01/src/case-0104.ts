import type { Route, Shape } from './store';
import { Route as R } from "./store";
export function f(route: R): number { return route.deps.some((x) => f(x) > 0) ? 1 : 0; }

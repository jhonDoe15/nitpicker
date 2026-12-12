import type { Route, Shape } from './store';
export function f(route: Route): unknown { return route.deps.map((dep) => <div data-x={f(dep) as string} />); }

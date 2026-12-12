import type { Route, Shape } from './store';
export function root(route: Route): Route { const next = route.parent; return next ? root(next) : route; }

import type { Route, Shape } from './store';
export class Walker { walk(route: Route): number { return route.deps.some((dep) => this.walk(dep)) ? 1 : 0; } }

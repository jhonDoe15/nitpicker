import type { Route, Shape } from './store';
export class Walker { walk(route: Route): number { return route.parent ? this.walk(route.parent) : 0; } }

import type { Route, Shape } from './store';
export class W { walk(route: Route): number; walk(route: Route, n?: number): number { return route.deps.some((x) => this.walk(x) > 0) ? 1 : 0; } }

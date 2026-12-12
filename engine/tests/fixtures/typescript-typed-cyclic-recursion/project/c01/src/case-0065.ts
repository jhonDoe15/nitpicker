import type { Route, Shape } from './store';
export abstract class W { abstract walk(route: Route): number; run(route: Route): number { return route.deps.some((x) => this.walk(x) > 0) ? 1 : 0; } }

import type { Route, Shape } from './store';
export class W { private walk(route: Route): number { return route.deps.some((x) => this.walk(x) > 0) ? 1 : 0; } }
export class V extends W { walk2(route: Route): number { return route.deps.length; } }

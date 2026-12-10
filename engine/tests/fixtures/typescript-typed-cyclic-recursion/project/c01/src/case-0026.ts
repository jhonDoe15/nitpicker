import type { Route, Shape } from './store';
export class W { walk(route: Route): number { return route.deps.some(function (dep) { return this.walk(dep) > 0; }) ? 1 : 0; } }

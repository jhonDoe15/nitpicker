import type { Route, Shape } from './store';
export class W { static walk(route: Route): number { return route.deps.some((x) => W.walk(x) > 0) ? 1 : 0; } }

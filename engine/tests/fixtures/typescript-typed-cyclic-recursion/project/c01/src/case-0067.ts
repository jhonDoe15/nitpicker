import type { Route, Shape } from './store';
export class W { get walk(): number { return 1; } }
export class Z { #walk(route: Route): number { return route.deps.some((x) => this.#walk(x) > 0) ? 1 : 0; } }

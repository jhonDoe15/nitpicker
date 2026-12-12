import type { Route, Shape } from './store';
export function f(route: { imports: Route[]; links: Route[] }): number { return route.imports.length + route.links.length; }
export function g(r: { links: { links: any[] }[] }): number { return r.links.some((x) => g(x) > 0) ? 1 : 0; }

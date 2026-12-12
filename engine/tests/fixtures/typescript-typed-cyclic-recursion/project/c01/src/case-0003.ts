import type { Route, Shape } from './store';
export function walk(route: Route): string[] { return (route.children ?? []).flatMap((child) => walk(child)); }

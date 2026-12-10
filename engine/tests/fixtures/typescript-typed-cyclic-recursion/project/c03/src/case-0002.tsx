import type { Route, Shape } from './store';
export function Stack(route: Route): unknown { return route.deps.map((dep) => <Stack key={dep.id} />) && route.deps.some((x) => Stack(x)); }

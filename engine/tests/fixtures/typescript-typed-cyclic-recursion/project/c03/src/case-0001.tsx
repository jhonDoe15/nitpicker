import type { Route, Shape } from './store';
export function Tree(props: { route: Route }): unknown { return props.route.deps.map((dep) => Tree({ route: dep })); }

import React, { lazy, Component } from 'react';
const Top = lazy(() => import('./top'));
export function Page() {
  const Inner = lazy(() => import('./inner'));
  return <Inner />;
}
export function useLoader() {
  return React.lazy(async () => { const module = await import('./hook'); return module; });
}
export class Old extends Component {
  Lazy = lazy(() => import('./class'));
}
export function helper() {
  return lazy(() => import('./helper'));
}
export { Top };

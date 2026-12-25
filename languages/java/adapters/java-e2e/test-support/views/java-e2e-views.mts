import { exceptionRoute as routeOf } from '../../../../../../shared/exceptions/rule-names.mts';

type Route = {
  readonly rule: string;
  readonly path: string | undefined;
  readonly function?: string | undefined;
  readonly name?: string | undefined;
  readonly key?: string | undefined;
};

export function exceptionRoute(route: Route): string | undefined {
  return routeOf({ function: undefined, name: undefined, key: undefined, ...route });
}

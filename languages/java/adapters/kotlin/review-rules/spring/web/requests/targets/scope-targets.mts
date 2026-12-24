import type { ScopeFact } from '../../../typed/spring-shapes.mts';
import type { Mode } from '../../../typed/request-types.mts';

type Target = { target: string; mode: Mode };

const VALUE_HOSTS = new Set(['let', 'also', 'takeIf', 'takeUnless', 'use']);
const RECEIVER_HOSTS = new Set(['apply', 'run', 'with']);
const ELEMENT_HOSTS = new Set([
  'all',
  'any',
  'associate',
  'associateBy',
  'associateWith',
  'count',
  'distinctBy',
  'filter',
  'filterIndexed',
  'filterNot',
  'find',
  'first',
  'firstNotNullOf',
  'firstNotNullOfOrNull',
  'firstOrNull',
  'flatMap',
  'forEach',
  'forEachIndexed',
  'groupBy',
  'last',
  'lastOrNull',
  'map',
  'mapIndexed',
  'mapIndexedNotNull',
  'mapNotNull',
  'none',
  'onEach',
  'partition',
  'single',
  'singleOrNull',
  'sortedBy',
  'sortedByDescending',
  'sumOf',
]);
const LOOPS = new Set(['loop', 'foreach']);

export const ALIAS: Mode = 'alias';
export const ELEMENT: Mode = 'element';

function parameterOf(scope: ScopeFact, position: number): string | undefined {
  const declared = scope.params?.[position]?.name ?? (position === 0 ? 'it' : undefined);
  return declared === undefined ? undefined : `${String(scope.id)}:${declared}`;
}

function hostModes(host: string): Mode[] {
  if (VALUE_HOSTS.has(host)) {
    return [ALIAS];
  }
  return ELEMENT_HOSTS.has(host) ? [ELEMENT] : [];
}

function lambdaTargets(scope: ScopeFact): Target[] {
  const host = scope.host ?? '';
  if (RECEIVER_HOSTS.has(host) && (scope.qualifier ?? scope.argument) !== undefined) {
    return [{ target: `${String(scope.id)}:this`, mode: ALIAS }];
  }
  const target = parameterOf(scope, host.includes('Indexed') ? 1 : 0);
  if (target === undefined) {
    return [];
  }
  return hostModes(host).map((mode) => ({ target, mode }));
}

export function scopeTargets(scope: ScopeFact): Target[] {
  if (LOOPS.has(scope.k)) {
    return (scope.params ?? []).map(({ name }) => ({
      target: `${String(scope.id)}:${name}`,
      mode: ELEMENT,
    }));
  }
  return scope.k === 'lambda' ? lambdaTargets(scope) : [];
}

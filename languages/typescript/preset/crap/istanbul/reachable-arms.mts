import { unreachableStarts } from '../../../adapters/quality-areas/reporting/source-files/fallbacks/unreachable-fallbacks.mts';
import { readTextIfExists } from '../../../../../shared/filesystem.mts';
import { lazy } from '../../../../../shared/rules/finding-parts.mts';
import { listOf } from '../../../../../shared/values/readers.mts';
import type { Fields } from '../crap-types.mts';
import { isPlainObject, parsePosition } from './spans.mts';

export type ReachableHits = (branch: Fields, hits: readonly number[]) => readonly number[];

function startOf(location: unknown): string {
  const start = isPlainObject(location) ? parsePosition(location.start) : undefined;
  return `${String(start?.line)}:${String(start?.column)}`;
}

export function reachableHitsOf(file: string): ReachableHits {
  const unreachable = lazy(() => unreachableStarts(readTextIfExists(file), file));
  return ({ type, locations }, hits) => {
    if (type !== 'binary-expr' || !hits.includes(0)) {
      return hits;
    }
    const arms = Array.isArray(locations) ? listOf(locations) : [];
    return hits.filter(
      (count, index) => index === 0 || count !== 0 || !unreachable().has(startOf(arms[index])),
    );
  };
}

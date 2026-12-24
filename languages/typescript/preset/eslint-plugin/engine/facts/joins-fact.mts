import path from 'node:path';
import { memoized } from '../../../../../../shared/values/caching/memoized.mts';
import { configuredStrategy } from '../../rules/joins/load-strategy.mts';

const strategyIn = memoized(configuredStrategy);

export function joinsFact(filename: string): Readonly<Record<string, string>> {
  return { 'load-strategy': strategyIn(path.dirname(filename)) };
}

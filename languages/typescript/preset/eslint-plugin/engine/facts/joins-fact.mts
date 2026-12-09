import path from 'node:path';
import { memoized } from '../../../../../../shared/values/caching/memoized.mts';
import { joinsByDefault } from '../../rules/joins/find-options.mts';

const joinsIn = memoized((directory: string): string => String(joinsByDefault(directory)));

export function joinsFact(filename: string): Readonly<Record<string, string>> {
  return { 'joins-by-default': joinsIn(path.dirname(filename)) };
}

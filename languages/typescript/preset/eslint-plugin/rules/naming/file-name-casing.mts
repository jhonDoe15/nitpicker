import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { readOnce } from '../../../../../../shared/values/caching/frozen-reads.mts';

const namesIn = readOnce((directory: string): string[] =>
  existsSync(directory) ? readdirSync(directory) : [],
);

export function siblingNames(filename: string): readonly string[] {
  return namesIn(path.dirname(filename));
}

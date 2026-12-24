import { accessSync, constants, existsSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../../shared/messages/troubleshooting.mts';
import { chainOf } from '../../../../shared/traversal.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

export const NO_CACHE_WARNING =
  'no writable findings cache, so the base side runs on every comparison; ' +
  'set NITPICKER_CACHE_DIR to a writable folder to reuse it.';

export type CacheFolderProblem = {
  readonly blocked: boolean;
  readonly warning: string;
};

function nearestExisting(directory: string): string {
  const searched = chainOf(directory, (current) => {
    const parent = path.dirname(current);
    return existsSync(current) || parent === current ? undefined : parent;
  });
  return searched.at(-1) ?? directory;
}

function problem(directory: string, reason: string, blocked: boolean): CacheFolderProblem {
  return {
    blocked,
    warning: textOf(
      withTroubleshooting(
        `the findings cache folder ${directory} cannot be written (${reason}), so results are not saved in it; ` +
          'set NITPICKER_CACHE_DIR to a writable folder.',
        TROUBLESHOOTING_ANCHORS.cacheFolderUnwritable,
      ),
    ),
  };
}

export function cacheFolderProblem(
  directory: string,
  access: (folder: string, mode: number) => void = accessSync,
): CacheFolderProblem | undefined {
  const nearest = nearestExisting(directory);
  try {
    if (!statSync(nearest).isDirectory()) {
      return problem(directory, `${nearest} is not a folder`, true);
    }
    access(nearest, constants.W_OK);
    return undefined;
  } catch (error) {
    return problem(directory, textOf(fieldOf(error, 'code')), false);
  }
}

export function checkedCacheFolder(directory: string | undefined): {
  readonly usable: string | undefined;
  readonly warnings: string[];
} {
  const problem = directory === undefined ? undefined : cacheFolderProblem(directory);
  return {
    usable: problem?.blocked === true ? undefined : directory,
    warnings: problem === undefined ? [] : [problem.warning],
  };
}

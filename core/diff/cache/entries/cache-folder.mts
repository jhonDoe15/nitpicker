import { accessSync, constants, existsSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../../shared/messages/troubleshooting.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

export type CacheFolderProblem = {
  readonly blocked: boolean;
  readonly warning: string;
};

function nearestExisting(directory: string): string {
  const parent = path.dirname(directory);
  return existsSync(directory) || parent === directory ? directory : nearestExisting(parent);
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

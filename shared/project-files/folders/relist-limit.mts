import path from 'node:path';
import { lastOf } from '../../lists/lists.mts';
import { byText } from '../../text-order/by-text.mts';

const MAX_RELISTED_FOLDERS = 64;
const ROOT_DIRECTORY = '.';

function outermost(folders: readonly string[]): string[] {
  const sorted = [...new Set(folders)].toSorted(byText);
  return sorted.filter(
    (folder) => !sorted.some((other) => other !== folder && folder.startsWith(`${other}/`)),
  );
}

function depthOf(folder: string): number {
  return folder === ROOT_DIRECTORY ? 0 : folder.split('/').length;
}

function deepestOf(folders: readonly string[]): number {
  return folders.reduce((deepest, folder) => Math.max(deepest, depthOf(folder)), 0);
}

export function withinRelistLimit(folders: readonly string[]): string[] {
  const rounds = [outermost(folders)];
  for (const current of rounds) {
    if (current.length > MAX_RELISTED_FOLDERS) {
      const deepest = deepestOf(current);
      rounds.push(
        outermost(
          current.map((folder) =>
            depthOf(folder) === deepest ? path.posix.dirname(folder) : folder,
          ),
        ),
      );
    }
  }
  return lastOf(rounds, []);
}

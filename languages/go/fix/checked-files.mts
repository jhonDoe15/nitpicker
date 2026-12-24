import { existsSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../../core/fix/typed/views/fix-views.mts';

const SKIPPED_FOLDERS = new Set(['testdata', 'vendor', 'node_modules']);
const HIDDEN = /^[._]/u;

function foldersOf(file: string): string[] {
  const parts = file.split('/').slice(0, -1);
  return parts.map((_, index) => parts.slice(0, index + 1).join('/'));
}

export function inCheckedModule(projectRoot: string): (file: string) => boolean {
  const skipped = new Map<string, boolean>();
  function isSkipped(folder: string): boolean {
    const known = skipped.get(folder);
    if (known !== undefined) {
      return known;
    }
    const name = path.posix.basename(folder);
    const result =
      SKIPPED_FOLDERS.has(name) ||
      HIDDEN.test(name) ||
      existsSync(containedPath(projectRoot, `${folder}/go.mod`));
    skipped.set(folder, result);
    return result;
  }
  return (file) => !HIDDEN.test(path.posix.basename(file)) && !foldersOf(file).some(isSkipped);
}

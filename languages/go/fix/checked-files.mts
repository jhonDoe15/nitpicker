import { existsSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../../core/fix/tool-steps/paths/contained-path.mts';
import { inMatchingFolder } from '../../../shared/project-files/folders/matching-folders.mts';

const SKIPPED_FOLDERS = new Set(['testdata', 'vendor', 'node_modules']);
const HIDDEN = /^[._]/u;

export function inCheckedModule(projectRoot: string): (file: string) => boolean {
  const isSkipped = inMatchingFolder((folder) => {
    const name = path.posix.basename(folder);
    return (
      SKIPPED_FOLDERS.has(name) ||
      HIDDEN.test(name) ||
      existsSync(containedPath(projectRoot, `${folder}/go.mod`))
    );
  });
  return (file) => !(HIDDEN.test(path.posix.basename(file)) || isSkipped(file));
}

import { existsSync } from 'node:fs';
import path from 'node:path';
import { sourceFilesUnder as untypedSourceFilesUnder } from '../../../../shared/renamed-clones/files.mts';
import { withoutImportOnlyClones as untypedWithoutImportOnlyClones } from '../../../../core/tooling/jscpd/import-only.mts';
import { skippedFolderGlobs as untypedSkippedFolderGlobs } from '../../../../core/tooling/jscpd/skipped-folders.mts';
import type { DuplicateClone } from '../../../../core/tooling/jscpd/duplicate-scan.mts';

export type Clone = DuplicateClone;

export const sourceFilesUnder: (
  projectRoot: string,
  roots: string[],
  extensions: string[],
) => string[] = untypedSourceFilesUnder;
export const withoutImportOnlyClones: (clones: Clone[], format: string) => Clone[] =
  untypedWithoutImportOnlyClones;
export const skippedFolderGlobs: (folders: readonly string[]) => string[] =
  untypedSkippedFolderGlobs;

export function existingRoot(projectRoot: string, root: string): boolean {
  const base = path.resolve(projectRoot);
  const full = path.resolve(base, root);
  if (full === base) {
    return existsSync(base);
  }
  if (!full.startsWith(base + path.sep)) {
    return false;
  }
  return existsSync(full);
}

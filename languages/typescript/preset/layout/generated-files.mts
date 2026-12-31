import { existsSync, readFileSync } from 'node:fs';
import { pathInside } from '../../../../shared/filesystem.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import {
  fileHasGeneratorHeader,
  hasGeneratorMarker,
} from '../../../../shared/conventions/generated/generator-marker.mts';
import type { MayHold } from '../../../../shared/engine/words/files-with-words.mts';
import { codeExtensionNames, mayBeGenerated } from '../layout.mts';

const CODE_FILE = new RegExp(`\\.(?:${codeExtensionNames.join('|')})$`, 'u');

function isMarkedGenerated(projectRoot: string, file: string): boolean {
  const absolute = CODE_FILE.test(file) ? pathInside(projectRoot, file) : undefined;
  if (absolute === undefined || !existsSync(absolute)) {
    return false;
  }
  return mayBeGenerated(file)
    ? hasGeneratorMarker(readFileSync(absolute, 'utf8')) || fileHasGeneratorHeader(absolute)
    : fileHasGeneratorHeader(absolute);
}

export function markedGeneratedFiles(
  projectRoot: string,
  mayHoldMarker: MayHold = () => true,
): string[] {
  return projectFilePaths(projectRoot).filter(
    (file) => mayHoldMarker(file) && isMarkedGenerated(projectRoot, file),
  );
}

import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import { isFile } from '../../../../shared/filesystem.mts';

export function javaFiles(roots: readonly string[]): string[] {
  return roots
    .flatMap((root) => (isFile(root) ? [root] : projectFilesUnder(root)))
    .filter((file) => file.endsWith('.java'))
    .sort();
}

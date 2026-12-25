import { isDirectory } from '../../../../../shared/filesystem.mts';
import path from 'node:path';

const JAVA_FOLDER = /(?<=(?:^|\/)src\/[^/]+\/)java$/u;
const COMPILED_WITH_JAVA = ['groovy', 'scala'];

export function jointSourceRoots(projectRoot: string, sourceRoots: readonly string[]): string[] {
  const beside = sourceRoots
    .filter((root) => JAVA_FOLDER.test(root))
    .flatMap((root) =>
      COMPILED_WITH_JAVA.map((language) => root.replace(JAVA_FOLDER, () => language)),
    )
    .filter((root) => isDirectory(path.join(projectRoot, root)));
  return [...new Set([...sourceRoots, ...beside])];
}

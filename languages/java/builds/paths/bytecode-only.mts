import path from 'node:path';
import type { RunNote } from '../../../../shared/values/findings.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';

const LANGUAGES = [
  { name: 'Groovy', extension: '.groovy' },
  { name: 'Scala', extension: '.scala' },
];
const SOURCE_FOLDER = /^src\/[^/]+\/(?:groovy|scala)\/./u;

function inSourceFolderOf(moduleDirs: readonly string[]): (file: string) => boolean {
  const folders = moduleDirs.map((dir) => path.posix.normalize(dir.replaceAll('\\', '/')));
  return (file) =>
    folders.some((folder) => {
      const prefix = folder === '.' ? '' : `${folder.replace(/\/$/u, '')}/`;
      return file.startsWith(prefix) && SOURCE_FOLDER.test(file.slice(prefix.length));
    });
}

export function bytecodeOnlyNotes(root: string, moduleDirs: readonly string[]): RunNote[] {
  const inModule = inSourceFolderOf(moduleDirs);
  const files = projectFilePaths(root, {
    keepFile: (file) => LANGUAGES.some(({ extension }) => file.endsWith(extension)),
  }).filter(inModule);
  return LANGUAGES.flatMap(({ name, extension }) => {
    const count = files.filter((file) => file.endsWith(extension)).length;
    return count === 0
      ? []
      : [
          {
            tool: 'java',
            message:
              `${String(count)} ${name} source ${count === 1 ? 'file was' : 'files were'} checked only as ` +
              'compiled classes (SpotBugs, coverage and the like). The style, structure and duplicate ' +
              `checks do not read ${name}.`,
          },
        ];
  });
}

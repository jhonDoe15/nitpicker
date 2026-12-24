import path from 'node:path';
import { outsideRootsNotice } from '../../../../shared/notices/outside-roots-message.mts';
import { globMatcher as untypedGlobMatcher } from '../../../../shared/paths/glob.mts';
import { isUnder } from '../analysis/python-sources.mts';
import { isGeneratedPython } from '../../libraries/generated-files.mts';
import {
  DOCUMENTATION_DIRECTORIES,
  INSTALLED_DIRECTORIES,
  NON_SOURCE_FILES,
} from '../../catalog/python-project.mts';
import { HIDDEN_FOLDER_PATH } from '../../../../shared/patterns/file-patterns.mts';

export type OutsideProject = {
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly exclude?: readonly string[];
  readonly isTestFile: (file: string) => boolean;
};

const globMatcher: (glob: string) => { test: (file: string) => boolean } = untypedGlobMatcher;
const PYTHON_FILE = /\.pyi?$/u;
const TOOL_FILES = new Set(['setup.py', 'noxfile.py', 'manage.py', 'tasks.py', 'conf.py']);
const SKIPPED_FOLDERS = new Set([
  ...INSTALLED_DIRECTORIES,
  ...DOCUMENTATION_DIRECTORIES,
  'build',
  'dist',
  'env',
  'venv',
]);

function isQuiet(file: string): boolean {
  const parts = file.split('/');
  const name = path.posix.basename(file);
  return (
    HIDDEN_FOLDER_PATH.test(file) ||
    parts.slice(0, -1).some((part) => SKIPPED_FOLDERS.has(part)) ||
    NON_SOURCE_FILES.has(name) ||
    TOOL_FILES.has(name)
  );
}

export function pythonOutsideRootsNotices(
  changedFiles: Iterable<string>,
  project: OutsideProject,
): string[] {
  const { projectRoot, sourceRoots, exclude = [], isTestFile } = project;
  const excluded = exclude.map((glob) => globMatcher(glob));
  const outside = [...changedFiles]
    .map((file) => file.replaceAll('\\', '/'))
    .filter(
      (file) =>
        PYTHON_FILE.test(file) &&
        !isQuiet(file) &&
        !isTestFile(file) &&
        !excluded.some((matcher) => matcher.test(file)) &&
        !sourceRoots.some((root) => isUnder(file, root)) &&
        !isGeneratedPython(projectRoot, file),
    );
  return outsideRootsNotice({
    files: outside,
    kind: 'Python',
    where: 'python.sourceRoots',
    effect: 'so only the lint and format checks see {them}',
    destination: 'under a source root or add {their} to python.sourceRoots',
  });
}

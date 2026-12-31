import { existsSync } from 'node:fs';
import path from 'node:path';
import type { CodeFileLayout } from '../layout-types.mts';
import { relativePath } from '../../../../../shared/paths/contained-path.mts';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { readOnce } from '../../../../../shared/values/caching/frozen-reads.mts';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';

export const DEPENDENCY_PATH_PATTERN = '(?:^|/)(?:node_modules|\\.yarn)(?:/|$)';
const DEPENDENCY_PATH = new RegExp(DEPENDENCY_PATH_PATTERN);

const sortedFilesOf = readOnce((layout: CodeFileLayout) =>
  memoized((projectRoot: string) =>
    memoized((root: string): readonly string[] =>
      codeFilesUnderRoot(layout, projectRoot, root).toSorted(),
    ),
  ),
);

export function codeFilesUnder(
  layout: CodeFileLayout,
  projectRoot: string,
  roots: readonly string[],
): string[] {
  const walked = roots.includes('.') ? ['.'] : [...new Set(roots)];
  const filesUnder = sortedFilesOf(layout)(projectRoot);
  return walked.flatMap((root) => filesUnder(root));
}

/** The files under one root, relative to the project, without installed packages. */
export function filesUnderRoot(projectRoot: string, root: string): string[] {
  function relativeOf(absolute: string): string {
    return relativePath(projectRoot, absolute).replaceAll('\\', '/');
  }
  const directory = directoryUnder(projectRoot, root);
  const folder = relativeOf(directory);
  const prefix = folder === '' ? '' : `${folder}/`;
  return projectFilePaths(directory, {
    skipDirectory: (absolute: string) => DEPENDENCY_PATH.test(relativeOf(absolute)),
  }).map((file) => `${prefix}${file}`.replaceAll('\\', '/'));
}

function codeFilesUnderRoot(layout: CodeFileLayout, projectRoot: string, root: string): string[] {
  return filesUnderRoot(projectRoot, root).filter(
    (name) => !layout.isGeneratedPath(name) && isCodeFile(layout, name),
  );
}

function isCodeFile(layout: CodeFileLayout, name: string): boolean {
  return (layout.isSourceFile(name) || layout.isTestFile(name)) && !layout.isExcluded(name);
}

function directoryUnder(projectRoot: string, root: string): string {
  const projectDirectory = path.resolve(projectRoot);
  const directory = path.resolve(projectDirectory, root);
  if (directory !== projectDirectory && !directory.startsWith(`${projectDirectory}${path.sep}`)) {
    throw new Error(`Source root is outside the project: ${root}`);
  }
  return directory;
}

export function existingRoots(projectRoot: string, roots: readonly string[]): string[] {
  return roots.filter((root) => existsSync(directoryUnder(projectRoot, root)));
}

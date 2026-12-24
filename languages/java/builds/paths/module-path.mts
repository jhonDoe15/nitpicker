import { existsSync } from 'node:fs';
import path from 'node:path';

function isWholeFolder(root: string): boolean {
  return root === '' || root === '.';
}

const BUILD_OUTPUTS = ['build', 'target', '.gradle'];
const BUILD_FILES = ['build.gradle', 'build.gradle.kts', 'pom.xml'];

export function underRoot(root: string, file: string): string {
  return isWholeFolder(root) ? file : `${root}/${file}`;
}

export function liesUnderRoot(root: string, file: string): boolean {
  return isWholeFolder(root) || file.startsWith(`${root}/`);
}

export function inModule(modulePath: string | undefined, relativePath: string): string {
  if (modulePath === undefined || modulePath === '') {
    return relativePath;
  }
  return isWholeFolder(relativePath)
    ? modulePath
    : path.posix.normalize(`${modulePath}/${relativePath}`);
}

function asDirectory(root: string): string {
  return path.posix.normalize(root).replace(/(?<=.)\/+$/u, '');
}

function inProject(modulePath: string, root: string): string | undefined {
  const slashed = root.replaceAll('\\', '/');
  if (slashed.startsWith('/') || /^[A-Za-z]:/u.test(slashed)) {
    return undefined;
  }
  const directory = asDirectory(path.posix.join(modulePath, slashed));
  return directory === '..' || directory.startsWith('../') ? undefined : directory;
}

export function rootsScope(
  roots: readonly string[],
  { moduleDir = '', modulePath = '' }: { moduleDir?: string; modulePath?: string } = {},
): string[] {
  const directories = (roots.length === 0 ? [moduleDir] : roots).map((root) =>
    inProject(modulePath, root),
  );
  return [
    ...new Set(directories.filter((directory): directory is string => directory !== undefined)),
  ];
}

export function liesInProject(
  projectPath: string,
  { modulePath = '' }: { modulePath?: string } = {},
): boolean {
  return inProject(modulePath, projectPath) !== undefined;
}

function isModuleFolder(folder: string, root: string): boolean {
  return isWholeFolder(root) || BUILD_FILES.some((name) => existsSync(path.join(folder, name)));
}

export function ownFilesOf(
  projectRoot: string,
  root: string,
  otherRoots: readonly string[],
): (file: string) => boolean {
  const folder = path.resolve(projectRoot, root);
  const nested = otherRoots
    .map((other) => path.relative(folder, path.resolve(projectRoot, other)))
    .filter((other) => other !== '' && other.split(path.sep)[0] !== '..');
  const apart = [...(isModuleFolder(folder, root) ? BUILD_OUTPUTS : []), ...nested].map(
    (inner) => path.join(folder, inner) + path.sep,
  );
  return (file) => {
    const full = path.resolve(projectRoot, file);
    return !apart.some((inner) => full.startsWith(inner));
  };
}

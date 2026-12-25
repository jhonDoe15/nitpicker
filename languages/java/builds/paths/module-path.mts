import { existsSync } from 'node:fs';
import path from 'node:path';

export function isWholeFolder(root: string): boolean {
  return root === '' || root === '.';
}

const BUILD_OUTPUTS = ['build', 'target', '.gradle'];
const BUILD_FILES = ['build.gradle', 'build.gradle.kts', 'pom.xml'];

export type GuardModule = {
  readonly moduleDir?: string | undefined;
  readonly modulePath?: string | undefined;
};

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
  { moduleDir = '', modulePath = '' }: GuardModule = {},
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
  { modulePath = '' }: Pick<GuardModule, 'modulePath'> = {},
): boolean {
  return inProject(modulePath, projectPath) !== undefined;
}

function isModuleFolder(folder: string, root: string): boolean {
  return isWholeFolder(root) || BUILD_FILES.some((name) => existsSync(path.join(folder, name)));
}

export function ownFilesOf(
  projectRoot: string,
  otherRoots: readonly string[],
): (root: string) => (file: string) => boolean {
  const others = [...new Set(otherRoots.map((other) => path.resolve(projectRoot, other)))];
  return (root) => {
    const folder = path.resolve(projectRoot, root);
    const inside = folder.endsWith(path.sep) ? folder : folder + path.sep;
    const outputs = isModuleFolder(folder, root)
      ? BUILD_OUTPUTS.map((output) => inside + output)
      : [];
    const nested = others.filter((other) => other.startsWith(inside));
    const apart = [...outputs, ...nested].map((inner) => inner + path.sep);
    return (file) => {
      const full = path.resolve(projectRoot, file);
      return !apart.some((inner) => full.startsWith(inner));
    };
  };
}

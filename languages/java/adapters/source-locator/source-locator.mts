import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../../shared/conventions/read-inside.mts';
import { isDirectory, isFile } from '../../../../shared/filesystem.mts';
import { declaredPackage } from '../../../../core/diff/comparison/moved-names/declared/declared-package.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { isWholeFolder, ownFilesOf, underRoot } from '../../builds/paths/module-path.mts';

export type Locate = (packageDirectory: string, fileName: string) => string | undefined;
type SourceFile = { readonly path: string; readonly full: string };
type DeclaredLookup = (packageName: string, fileName: string) => string | undefined;

const BUILD_OUTPUT = /(?:^|\/)(?:build|target)\//u;
const SOURCE_FILE = /\.(?:java|kt)$/u;

export function sourceLocator(projectRoot: string, sourceRoots: readonly string[]): Locate {
  const declared = declaredLookup(projectRoot, sourceRoots);
  return (packageDirectory, fileName) => {
    const direct = sourceRoots
      .map((sourceRoot) =>
        underRoot(sourceRoot, [packageDirectory, fileName].filter(Boolean).join('/')),
      )
      .find((candidate) => {
        const full = resolveInside(projectRoot, candidate);
        return full !== undefined && existsSync(full);
      });
    if (direct !== undefined || !SOURCE_FILE.test(fileName)) {
      return direct;
    }
    return declared(packageDirectory.replaceAll('/', '.'), fileName);
  };
}

export function sourceFileOf(
  locate: Locate,
  className: string,
  fileName: string | undefined,
): string | undefined {
  const parts = className.split('.');
  const directory = parts.slice(0, -1).join('/');
  const simple = className.slice(className.lastIndexOf('.') + 1).replace(/\$[\s\S]*$/u, '');
  return fileName === undefined
    ? (locate(directory, `${simple}.java`) ?? locate(directory, `${simple}.kt`))
    : locate(directory, fileName);
}

function declaredLookup(projectRoot: string, sourceRoots: readonly string[]): DeclaredLookup {
  const packages = new Map<string, string | undefined>();
  let byName: Map<string, SourceFile[]> | undefined;
  function packageOf({ full }: SourceFile): string | undefined {
    if (!packages.has(full)) {
      packages.set(full, isFile(full) ? sourcePackage(readFileSync(full, 'utf8')) : undefined);
    }
    return packages.get(full);
  }
  return (packageName, fileName) => {
    byName ??= Map.groupBy(sourceFiles(projectRoot, sourceRoots), ({ full }) =>
      path.basename(full),
    );
    return byName.get(fileName)?.find((file) => packageOf(file) === packageName)?.path;
  };
}

function projectSources(projectRoot: string): SourceFile[] {
  const isOwn = ownFilesOf(projectRoot, [])('');
  const files = projectFilePaths(projectRoot, { keepFile: (file) => SOURCE_FILE.test(file) });
  const [written = [], built = []] = [false, true].map((isBuilt) =>
    files.filter((file) => isOwn(file) && BUILD_OUTPUT.test(file) === isBuilt),
  );
  return [...written, ...built].map((file) => ({ path: file, full: path.join(projectRoot, file) }));
}

function sourceFiles(projectRoot: string, sourceRoots: readonly string[]): SourceFile[] {
  return sourceRoots.flatMap((sourceRoot) => {
    if (isWholeFolder(sourceRoot)) {
      return projectSources(projectRoot);
    }
    const directory = resolveInside(projectRoot, sourceRoot);
    if (directory === undefined || !isDirectory(directory)) {
      return [];
    }
    return readdirSync(directory, { recursive: true, encoding: 'utf8' })
      .filter((entry) => SOURCE_FILE.test(entry))
      .map((entry) => ({
        path: underRoot(sourceRoot, entry.replaceAll('\\', '/')),
        full: path.join(directory, entry),
      }));
  });
}

export function classFile(
  className: string,
  { locate, sourceRoots }: { readonly locate: Locate; readonly sourceRoots: readonly string[] },
): string {
  const relative = `${className.replaceAll('.', '/')}.java`;
  const slash = relative.lastIndexOf('/');
  return (
    locate(relative.slice(0, Math.max(slash, 0)), relative.slice(slash + 1)) ??
    underRoot(sourceRoots[0] ?? '', relative)
  );
}

export function sourcePackage(text: string | undefined): string | undefined {
  return declaredPackage(text?.replaceAll('\uFFFD', '_'));
}

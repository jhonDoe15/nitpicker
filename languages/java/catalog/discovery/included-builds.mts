import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { filesUnder as untypedFilesUnder } from '../../../../shared/filesystem.mts';
import { containedPath as untypedContainedPath } from '../../../../shared/paths/contained-path.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { BUILD_LOGIC_FOLDERS } from './kotlin-plugin.mts';

const filesUnder: (
  root: string,
  options: {
    readonly skipDirectory: (absolute: string, entry: { readonly name: string }) => boolean;
  },
) => Iterable<string> = untypedFilesUnder;
const containedPath: (
  root: string,
  relative: string,
  options: { readonly outside: (relative: string) => string },
) => string = untypedContainedPath;

export const GRADLE_SETTINGS = ['settings.gradle', 'settings.gradle.kts'];
const INCLUDE_BUILD = /includeBuild(?:\s*\(\s*(?:file\s*\(\s*)?|\s+)["']([^"']+)["']/gu;
const SUBPROJECT_INCLUDE = /(?:^|[\s;])include\s*(?:\(\s*)?["']/mu;
const JVM_SOURCE = /\.(?:java|kt)$/u;
const SOURCE_FOLDER = /(?:^|\/)src\//u;
const BUILD_FILES = ['build.gradle', 'build.gradle.kts'];

type SourceSearch = {
  readonly counts?: (file: string) => boolean;
  readonly isLeftOut?: (folder: string) => boolean;
};
const SKIPPED_FOLDERS = new Set(['build', 'node_modules', 'out', 'target', ...BUILD_LOGIC_FOLDERS]);

function settingsFiles(directory: string): string[] {
  return GRADLE_SETTINGS.map((name) =>
    containedPath(directory, name, {
      outside: (relative: string) => `${relative} leaves ${directory}`,
    }),
  ).filter((file) => existsSync(file));
}

function settingsText(directory: string): string {
  return settingsFiles(directory)
    .map((file) => readFileSync(file, 'utf8'))
    .join('\n');
}

export function hasGradleSettings(directory: string): boolean {
  return settingsFiles(directory).length > 0;
}

export function includedBuilds(directory: string): string[] {
  return [...settingsText(directory).matchAll(INCLUDE_BUILD)].map((match) => textOf(match[1]));
}

export function includesSubprojects(directory: string): boolean {
  return SUBPROJECT_INCLUDE.test(settingsText(directory));
}

function hasSource(
  directory: string,
  { counts = () => true, isLeftOut = () => false }: SourceSearch = {},
): boolean {
  if (!existsSync(directory)) {
    return false;
  }
  const files = filesUnder(directory, {
    skipDirectory: (absolute, entry) =>
      entry.name.startsWith('.') || SKIPPED_FOLDERS.has(entry.name) || isLeftOut(absolute),
  });
  for (const file of files) {
    if (JVM_SOURCE.test(file) && counts(file)) {
      return true;
    }
  }
  return false;
}

export function hasJvmSources(directory: string): boolean {
  return hasSource(directory);
}

function liesInModule(directory: string, folder: string): boolean {
  return (
    folder !== directory &&
    (BUILD_FILES.some((name) => existsSync(path.join(folder, name))) ||
      liesInModule(directory, path.dirname(folder)))
  );
}

export function holdsBuildSources(directory: string): boolean {
  return hasSource(directory, {
    counts: (file) =>
      SOURCE_FOLDER.test(path.relative(directory, file).replaceAll(path.sep, '/')) ||
      liesInModule(directory, path.dirname(file)),
    isLeftOut: hasGradleSettings,
  });
}

export function includedSourceBuilds(directory: string): string[] {
  const folders = includedBuilds(directory)
    .map((written: string) =>
      path.posix.normalize(written.replaceAll('\\', '/')).replace(/\/+$/u, ''),
    )
    .filter(
      (folder) =>
        folder !== '.' &&
        !folder.startsWith('..') &&
        !path.posix.isAbsolute(folder) &&
        !BUILD_LOGIC_FOLDERS.includes(path.posix.basename(folder)) &&
        hasGradleSettings(path.join(directory, folder)) &&
        hasJvmSources(path.join(directory, folder)),
    );
  return [...new Set(folders)].toSorted();
}

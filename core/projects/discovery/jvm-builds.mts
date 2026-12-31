import path from 'node:path';
import type { WorkspaceDeclaration, WorkspaceMember } from '../project-types.mts';
import {
  directoriesWith,
  isInside,
  isSkippedLocation,
  outermost,
  readTextInside,
  statInside,
} from './repository-files.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';
import { present } from '../../../shared/near-duplicates/tree/nodes.mts';

const {
  buildLogicFolders: BUILD_LOGIC_FOLDERS,
  hasGradleSettings,
  hasJvmSources,
  includedBuilds,
  includedSourceBuilds,
  includesSubprojects,
} = DESCRIPTORS.java.discovery;

export const JVM_MARKERS = [
  'settings.gradle',
  'settings.gradle.kts',
  'build.gradle',
  'build.gradle.kts',
  'pom.xml',
];
const GRADLE_MARKERS = JVM_MARKERS.filter((marker) => marker.includes('gradle'));
const SETTINGS_FILES = JVM_MARKERS.filter((marker) => marker.startsWith('settings.'));
const BUILD_FILES = GRADLE_MARKERS.filter((marker) => marker.startsWith('build.'));
const JVM_SOURCE = /\.(?:java|kt)$/u;
const MAVEN_MODULE = /<module>\s*([^<\s]+)\s*<\/module>/gu;
const COMPOSITE_ORIGIN = 'Gradle includeBuild';

function isGradle(root: string, directory: string): boolean {
  return GRADLE_MARKERS.some((marker) => statInside(root, directory, marker) !== undefined);
}

function originOf(root: string, directory: string): string {
  return isGradle(root, directory) ? 'Gradle build' : 'Maven build';
}

function relativeTo(directory: string, parent: string): string {
  return parent === '.' ? directory : directory.slice(parent.length + 1);
}

function mavenModules(root: string, directory: string): string[] {
  const pom = readTextInside(root, path.join(directory, 'pom.xml'));
  return [...pom.matchAll(MAVEN_MODULE)].map((match) =>
    path.posix.normalize(present(match[1]).replace(/\/?pom\.xml$/u, '')).replace(/\/+$/u, ''),
  );
}

function enclosingBuilds(directory: string, jvmDirectories: readonly string[]): string[] {
  return jvmDirectories.filter((other) => other !== directory && isInside(directory, other));
}

function isSeparateBuild(
  root: string,
  directory: string,
  jvmDirectories: readonly string[],
): boolean {
  if (hasGradleSettings(path.join(root, directory))) {
    return true;
  }
  if (isGradle(root, directory)) {
    return false;
  }
  return !enclosingBuilds(directory, jvmDirectories).some((parent) =>
    mavenModules(root, parent).includes(relativeTo(directory, parent)),
  );
}

export function isBuildModule(
  root: string,
  directory: string,
  jvmDirectories: readonly string[],
): boolean {
  return (
    enclosingBuilds(directory, jvmDirectories).length > 0 &&
    !isSeparateBuild(root, directory, jvmDirectories)
  );
}

function isSourceBuild(root: string, directory: string): boolean {
  return (
    !BUILD_LOGIC_FOLDERS.includes(path.posix.basename(directory)) &&
    hasJvmSources(path.join(root, directory))
  );
}

export function jvmBuilds(root: string, directories: readonly string[]): WorkspaceMember[] {
  const candidates = directories.filter(
    (directory) => directory === '.' || !isSkippedLocation(directory),
  );
  const outer = outermost(candidates, { rootContainsAll: true });
  const nested = candidates.filter(
    (directory) =>
      !outer.includes(directory) &&
      isSeparateBuild(root, directory, candidates) &&
      isSourceBuild(root, directory),
  );
  return [...outer, ...nested].map((directory) => ({
    path: directory,
    origin: originOf(root, directory),
  }));
}

function isBuildLogic(file: string): boolean {
  return file.split('/').some((segment) => BUILD_LOGIC_FOLDERS.includes(segment));
}

function insideRoot(folder: string): boolean {
  return folder !== '.' && !folder.startsWith('..') && !path.posix.isAbsolute(folder);
}

function buildsWrittenIn(root: string, folder: string): string[] {
  return includedBuilds(path.resolve(root, folder))
    .map((written) => path.posix.join(folder, written.replaceAll('\\', '/')).replace(/\/+$/u, ''))
    .filter(insideRoot);
}

function writtenBuilds(root: string): string[] {
  const found = new Set(['.']);
  for (const folder of found) {
    for (const build of buildsWrittenIn(root, folder)) {
      found.add(build);
    }
  }
  return [...found].slice(1);
}

function topBuildSources(root: string, files: readonly string[]): string[] {
  const apart = [...directoriesWith(root, files, SETTINGS_FILES), ...writtenBuilds(root)].filter(
    (folder) => folder !== '.',
  );
  return files.filter(
    (file) =>
      JVM_SOURCE.test(file) &&
      !isBuildLogic(file) &&
      !apart.some((folder) => isInside(file, folder)) &&
      statInside(root, file) !== undefined,
  );
}

function looksBuilt(file: string, modules: readonly string[]): boolean {
  const segments = file.split('/');
  const source = segments.indexOf('src');
  if (source >= 0) {
    const above = segments.slice(0, source).join('/') || '.';
    return !isSkippedLocation(above) && segments[source + 2] !== 'resources';
  }
  return modules.some((module) => isInside(file, module) && !isSkippedLocation(module));
}

function topBuildJoins(root: string, files: readonly string[]): boolean {
  if (includesSubprojects(root)) {
    return true;
  }
  const modules = directoriesWith(root, files, BUILD_FILES).filter((folder) => folder !== '.');
  return topBuildSources(root, files).some((file) => looksBuilt(file, modules));
}

function topFolder(file: string): string {
  const [first = file] = file.split('/');
  return first;
}

export function uncheckedGradleCode(root: string, files: readonly string[]): string[] {
  if (!hasGradleSettings(root)) {
    return [];
  }
  const members = includedSourceBuilds(root);
  const missed = writtenBuilds(root).filter(
    (folder) =>
      !members.includes(folder) && !isBuildLogic(folder) && hasJvmSources(path.join(root, folder)),
  );
  const loose =
    members.length === 0 || topBuildJoins(root, files)
      ? []
      : topBuildSources(root, files)
          .filter((file) => !isSkippedLocation(path.posix.dirname(file)))
          .map(topFolder);
  return [...new Set([...missed, ...loose])].toSorted();
}

/** Whether the settings of a folder include builds with code of their own. */
export function declaresGradleComposite(directory: string): boolean {
  return includedSourceBuilds(directory).length > 0;
}

export function gradleComposite(root: string, files: readonly string[]): WorkspaceDeclaration {
  const builds = includedSourceBuilds(root);
  if (builds.length === 0) {
    return { declared: false, members: [] };
  }
  const own = topBuildJoins(root, files);
  return {
    declared: true,
    presets: ['java', 'kotlin'],
    members: [
      ...(own ? [{ path: '.', origin: COMPOSITE_ORIGIN }] : []),
      ...builds.map((build) => ({ path: build, origin: COMPOSITE_ORIGIN })),
    ],
  };
}

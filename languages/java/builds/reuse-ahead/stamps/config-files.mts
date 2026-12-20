import { readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { testResourceRoots } from '../../../adapters/spring/spring-profiles.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';

const MAIN_RESOURCES = 'src/main/resources';
const CONFIG_FOLDER = 'config';

function filesIn(projectRoot: string, folder: string): string[] {
  const directory = resolveInside(projectRoot, folder);
  if (
    directory === undefined ||
    statSync(directory, { throwIfNoEntry: false })?.isDirectory() !== true
  ) {
    return [];
  }
  return readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.posix.join(folder, entry.name));
}

function resourceFolders(project: unknown): string[] {
  const roots = [
    MAIN_RESOURCES,
    ...textsOf(fieldOf(project, 'resourceRoots')),
    ...testResourceRoots(textsOf(fieldOf(project, 'testSourceRoots'))),
  ].map((root) => path.posix.normalize(root.replaceAll('\\', '/')).replace(/\/+$/u, ''));
  return roots.flatMap((root) => [root, path.posix.join(root, CONFIG_FOLDER)]);
}

/**
 * The files the Spring rules of the review part may read beside the sources: every file directly
 * in a resource folder of a project or its `config` folder, main and test, so a result computed
 * during the build is dropped when the build changed one of them.
 */
export function configFiles(projectRoot: string, projects: readonly unknown[]): string[] {
  const folders = new Set(projects.flatMap(resourceFolders));
  return [...folders].flatMap((folder) => filesIn(projectRoot, folder)).toSorted();
}

import path from 'node:path';
import { isFile, isStrictlyInside } from '../../../shared/filesystem.mts';
import { chainOf, parentDirectory } from '../../../shared/traversal.mts';
import { fieldOf, fieldsOf, isPlainObject, textsOf } from '../../../shared/values/readers.mts';
import { parsedToml, readToml } from './uv-workspace.mts';

export const CARGO_MANIFEST = 'Cargo.toml';
const WORKSPACE = 'workspace';
const DEPENDENCY_TABLES = ['dependencies', 'dev-dependencies', 'build-dependencies'];

export function cargoWorkspaceSection(manifest: unknown): Record<string, unknown> | undefined {
  const workspace = fieldOf(manifest, WORKSPACE);
  return isPlainObject(workspace) ? workspace : undefined;
}

export function readCargoManifest(directory: string): unknown {
  return readToml(path.join(directory, CARGO_MANIFEST));
}

export function declaresCargoWorkspace(text: string): boolean {
  return cargoWorkspaceSection(parsedToml(text).value) !== undefined;
}

function dependencyEntries(manifest: unknown): [string, unknown][] {
  const platforms = Object.values(fieldsOf(fieldOf(manifest, 'target')));
  return [manifest, ...platforms].flatMap((holder) =>
    DEPENDENCY_TABLES.flatMap((table) => Object.entries(fieldsOf(fieldOf(holder, table)))),
  );
}

function pathOf(dependency: unknown): string | undefined {
  const folder = fieldOf(dependency, 'path');
  return typeof folder === 'string' ? folder : undefined;
}

function workspaceAround(
  directory: string,
): { readonly directory: string; readonly manifest: unknown } | undefined {
  for (const folder of chainOf(directory, parentDirectory)) {
    const manifest = readCargoManifest(folder);
    if (cargoWorkspaceSection(manifest) !== undefined) {
      return { directory: folder, manifest };
    }
  }
  return undefined;
}

export function pathDependencies(directory: string, manifest: unknown): string[] {
  const entries = dependencyEntries(manifest);
  const inherited = entries.filter(([, entry]) => fieldOf(entry, WORKSPACE) === true);
  const root = inherited.length === 0 ? undefined : workspaceAround(directory);
  const shared = fieldOf(fieldOf(root?.manifest, WORKSPACE), 'dependencies');
  const own = entries.flatMap(([, entry]) => {
    const folder = pathOf(entry);
    return folder === undefined ? [] : [path.resolve(directory, folder)];
  });
  const fromRoot = inherited.flatMap(([name]) => {
    const folder = pathOf(fieldOf(shared, name));
    return root === undefined || folder === undefined ? [] : [path.resolve(root.directory, folder)];
  });
  return [...new Set([...own, ...fromRoot])];
}

function normalizeFolder(pattern: string): string {
  return path.posix.normalize(pattern.replaceAll('\\', '/')).replace(/\/+$/u, '');
}

function isExcludedPath(directory: string, target: string, exclude: readonly string[]): boolean {
  const relative = path.relative(directory, target).split(path.sep).join('/');
  return exclude.some((entry) => {
    const folder = normalizeFolder(entry);
    return folder === '.' || relative === folder || relative.startsWith(`${folder}/`);
  });
}

export function hasCargoWorkspace(directory: string): boolean {
  const manifest = readCargoManifest(directory);
  const workspace = cargoWorkspaceSection(manifest);
  if (workspace === undefined) {
    return false;
  }
  const members = textsOf(fieldOf(workspace, 'members'))
    .map(normalizeFolder)
    .filter((entry) => entry !== '.' && entry !== '');
  if (members.length > 0) {
    return true;
  }
  const exclude = textsOf(fieldOf(workspace, 'exclude'));
  return pathDependencies(directory, manifest).some(
    (dependency) =>
      isStrictlyInside(directory, dependency) &&
      !isExcludedPath(directory, dependency, exclude) &&
      isFile(path.join(dependency, CARGO_MANIFEST)),
  );
}

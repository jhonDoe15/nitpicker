import path from 'node:path';
import { parseToml } from '../../../configuration/project-checks/uv-workspace.mts';
import { chainOf, parentDirectory } from '../../../../shared/traversal.mts';
import { fieldOf, fieldsOf, isPlainObject, textsOf } from '../../../../shared/values/readers.mts';
import { readTextInside } from '../repository-files.mts';

export const CARGO_MANIFEST = 'Cargo.toml';

export type CargoWorkspaceTable = {
  readonly members: readonly string[];
  readonly exclude: readonly string[];
};

const WORKSPACE = 'workspace';
const DEPENDENCY_TABLES = ['dependencies', 'dev-dependencies', 'build-dependencies'];

function parsedManifest(text: string): { readonly value: unknown; readonly unreadable?: true } {
  try {
    return { value: parseToml(text) };
  } catch {
    return { value: undefined, unreadable: true };
  }
}

export function readCargoManifest(directory: string): unknown {
  return parsedManifest(readTextInside(directory, CARGO_MANIFEST)).value;
}

function workspaceTable(manifest: unknown): unknown {
  const workspace = fieldOf(manifest, WORKSPACE);
  return isPlainObject(workspace) ? workspace : undefined;
}

export function cargoWorkspaceTable(manifest: unknown): CargoWorkspaceTable | undefined {
  const workspace = workspaceTable(manifest);
  return workspace === undefined
    ? undefined
    : {
        members: textsOf(fieldOf(workspace, 'members')),
        exclude: textsOf(fieldOf(workspace, 'exclude')),
      };
}

export function holdsCargoWorkspace(directory: string): boolean {
  return workspaceTable(readCargoManifest(directory)) !== undefined;
}

export function declaresCargoProject(directory: string): boolean {
  const manifest = readCargoManifest(directory);
  return workspaceTable(manifest) !== undefined || isPlainObject(fieldOf(manifest, 'package'));
}

export function declaresCargoWorkspace(text: string): boolean {
  return workspaceTable(parsedManifest(text).value) !== undefined;
}

export function cargoPackageName(manifest: unknown): string | undefined {
  const name = fieldOf(fieldOf(manifest, 'package'), 'name');
  return typeof name === 'string' && name !== '' ? name : undefined;
}

type Root = { readonly directory: string; readonly manifest: unknown };

function workspaceAround(directory: string): Root | undefined {
  for (const folder of chainOf(directory, parentDirectory)) {
    const manifest = readCargoManifest(folder);
    if (workspaceTable(manifest) !== undefined) {
      return { directory: folder, manifest };
    }
  }
  return undefined;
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

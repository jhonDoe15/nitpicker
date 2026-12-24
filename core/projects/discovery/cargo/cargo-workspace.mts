import path from 'node:path';
import type { WorkspaceDeclaration, WorkspaceMember } from '../../project-types.mts';
import { workspaceMembers } from '../javascript-workspaces.mts';
import { isInside } from '../repository-files.mts';
import {
  cargoPackageName,
  cargoWorkspaceTable,
  pathDependencies,
  readCargoManifest,
  type CargoWorkspaceTable,
} from './cargo-manifest.mts';

export const CARGO_ORIGIN = 'Cargo workspace';
const RUST_PRESET = 'rust';

type Folders = { readonly packages: readonly string[]; readonly submodules: readonly string[] };

function folderOf(pattern: string): string {
  return path.posix.normalize(pattern).replace(/\/+$/u, '');
}

function excluder({ members, exclude }: CargoWorkspaceTable): (folder: string) => boolean {
  return (folder) =>
    exclude.some((excluded) => isInside(folder, folderOf(excluded))) &&
    !members.some((member) => isInside(folder, folderOf(member)));
}

function relativeTo(root: string, folder: string): string {
  return path.relative(root, folder).split(path.sep).join('/') || '.';
}

function withPathDependencies(
  root: string,
  listed: readonly string[],
  accepts: (folder: string) => boolean,
): string[] {
  const found = new Set(['.', ...listed]);
  for (const folder of found) {
    const directory = path.join(root, folder);
    for (const dependency of pathDependencies(directory, readCargoManifest(directory))) {
      const inside = relativeTo(root, dependency);
      if (accepts(inside)) {
        found.add(inside);
      }
    }
  }
  return [...found].filter((folder) => folder !== '.');
}

function member(folder: string): WorkspaceMember {
  return { path: folder, origin: CARGO_ORIGIN, detectedPreset: RUST_PRESET, workspace: '.' };
}

export function cargoWorkspace(
  root: string,
  { packages, submodules }: Folders,
): WorkspaceDeclaration {
  const manifest = readCargoManifest(root);
  const table = cargoWorkspaceTable(manifest);
  if (table === undefined) {
    return { declared: false, members: [] };
  }
  const isExcluded = excluder(table);
  const listed = workspaceMembers(table.members.map(folderOf), [
    ...new Set([...packages, ...submodules]),
  ]).filter((folder) => !isExcluded(folder));
  const folders = withPathDependencies(
    root,
    listed,
    (folder) => packages.includes(folder) && !isExcluded(folder),
  );
  const own = cargoPackageName(manifest) === undefined ? [] : ['.'];
  return { declared: true, members: [...own, ...folders].map(member) };
}

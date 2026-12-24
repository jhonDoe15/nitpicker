import path from 'node:path';
import type { DependencyUnit } from '../../../project-types.mts';
import { posixRelative } from '../../../../../shared/project-files/tree-walk.mts';
import {
  cargoPackageName,
  pathDependencies,
  readCargoManifest,
} from '../../../discovery/cargo/cargo-manifest.mts';

export function cargoUnit(directory: string): DependencyUnit | undefined {
  const manifest = readCargoManifest(directory);
  if (cargoPackageName(manifest) === undefined) {
    return undefined;
  }
  return {
    names: [],
    needs: [],
    folders: pathDependencies(directory, manifest).map((folder) =>
      posixRelative(directory, folder),
    ),
  };
}

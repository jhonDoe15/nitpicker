import {
  CARGO_MANIFEST,
  cargoWorkspaceSection,
  declaresCargoWorkspace,
  pathDependencies,
  readCargoManifest,
} from '../../../configuration/project-checks/cargo-workspace.mts';
import { fieldOf, isPlainObject, textsOf } from '../../../../shared/values/readers.mts';

export { CARGO_MANIFEST, declaresCargoWorkspace, pathDependencies, readCargoManifest };

export type CargoWorkspaceTable = {
  readonly members: readonly string[];
  readonly exclude: readonly string[];
};

export function cargoWorkspaceTable(manifest: unknown): CargoWorkspaceTable | undefined {
  const workspace = cargoWorkspaceSection(manifest);
  return workspace === undefined
    ? undefined
    : {
        members: textsOf(fieldOf(workspace, 'members')),
        exclude: textsOf(fieldOf(workspace, 'exclude')),
      };
}

export function declaresCargoProject(directory: string): boolean {
  const manifest = readCargoManifest(directory);
  return (
    cargoWorkspaceSection(manifest) !== undefined || isPlainObject(fieldOf(manifest, 'package'))
  );
}

export function cargoPackageName(manifest: unknown): string | undefined {
  const name = fieldOf(fieldOf(manifest, 'package'), 'name');
  return typeof name === 'string' && name !== '' ? name : undefined;
}

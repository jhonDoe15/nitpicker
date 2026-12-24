import path from 'node:path';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';
import type { CargoPackage, CargoWorkspace, RustContext } from '../rust-types.mts';

export type CargoScope =
  | { readonly kind: 'folder' }
  | {
      readonly kind: 'workspace';
      readonly checked: readonly string[];
      readonly elsewhere: readonly string[];
    };

function namesOf(packages: readonly CargoPackage[]): string[] {
  return packages.map(({ name }) => name).toSorted();
}

export function cargoScope(context: RustContext, workspace: CargoWorkspace): CargoScope {
  const root = path.resolve(context.projectRoot);
  if (path.resolve(workspace.workspaceRoot) !== root) {
    return { kind: 'folder' };
  }
  const nested = (context.nestedProjects ?? []).map((folder) => path.resolve(root, folder));
  function isElsewhere({ manifestPath }: CargoPackage): boolean {
    const own = path.dirname(manifestPath);
    return nested.some((folder) => folder === own || isStrictlyInside(folder, own));
  }
  return {
    kind: 'workspace',
    checked: namesOf(workspace.packages.filter((member) => !isElsewhere(member))),
    elsewhere: namesOf(workspace.packages.filter(isElsewhere)),
  };
}

export function hasPackages(context: RustContext, workspace: CargoWorkspace): boolean {
  const scope = cargoScope(context, workspace);
  return scope.kind === 'folder' || scope.checked.length > 0 || scope.elsewhere.length === 0;
}

export function workspaceArguments(context: RustContext, workspace: CargoWorkspace): string[] {
  const scope = cargoScope(context, workspace);
  return scope.kind === 'folder'
    ? []
    : ['--workspace', ...scope.elsewhere.flatMap((name) => ['--exclude', name])];
}

export function packageArguments(
  context: RustContext,
  workspace: CargoWorkspace,
  { option, all }: { readonly option: string; readonly all: string },
): string[] {
  const scope = cargoScope(context, workspace);
  if (scope.kind === 'folder') {
    return [];
  }
  return scope.elsewhere.length === 0 ? [all] : scope.checked.flatMap((name) => [option, name]);
}

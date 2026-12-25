import path from 'node:path';
import { PACKAGE_RULE_IDS } from '../../../../../../shared/project-rules/hygiene-rules.mts';
import { type LoadedPackages, loadedPackages } from '../entries/loaded/loaded-packages.mts';
import type { LoadingLayout, LoadingProject } from '../entries/loaded/project-code.mts';

export function loadedByName(
  project: LoadingProject,
  layout: LoadingLayout,
  unusedFiles: ReadonlySet<unknown>,
): (finding: {
  readonly rule: string;
  readonly symbol?: string;
  readonly path: string;
}) => boolean {
  let loaded: LoadedPackages[] | undefined;
  return ({ rule, symbol, path: manifest }) => {
    if (rule !== PACKAGE_RULE_IDS.unusedDependency || symbol === undefined) {
      return false;
    }
    loaded ??= (loadedPackages(project, layout) ?? []).filter(({ by }) => !unusedFiles.has(by));
    const folder = path.posix.dirname(manifest);
    return loaded.some(
      ({ by, packages }) =>
        packages.includes(symbol) && (folder === '.' || by.startsWith(`${folder}/`)),
    );
  };
}

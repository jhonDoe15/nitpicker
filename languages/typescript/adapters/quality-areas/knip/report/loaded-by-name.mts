import { PACKAGE_RULE_IDS } from '../../../../../../shared/project-rules/hygiene-rules.mts';
import { loadedPackages } from '../entries/loaded/loaded-packages.mts';
import type { LoadingLayout, LoadingProject } from '../entries/loaded/project-code.mts';

export function loadedByName(
  project: LoadingProject,
  layout: LoadingLayout,
  unusedFiles: ReadonlySet<unknown>,
): (finding: { readonly rule: string; readonly symbol?: string }) => boolean {
  let loaded: Set<string> | undefined;
  return ({ rule, symbol }) => {
    if (rule !== PACKAGE_RULE_IDS.unusedDependency || symbol === undefined) {
      return false;
    }
    loaded ??= new Set(
      (loadedPackages(project, layout) ?? [])
        .filter(({ by }) => !unusedFiles.has(by))
        .flatMap(({ packages }) => packages),
    );
    return loaded.has(symbol);
  };
}

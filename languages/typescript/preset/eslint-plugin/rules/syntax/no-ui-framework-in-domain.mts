import { packageSpecifierPattern, uiFrameworks } from '../../../architecture/domain-packages.mts';
import { reachableModules, resolveModuleSpecifier } from '../../../modules/module-resolution.mts';
import { moduleSourcesOf } from '../../../modules/module-sources.mts';

export const UI_FRAMEWORK = packageSpecifierPattern(uiFrameworks);
const SHARED_MODULE = /(?:^|\/)main\/shared\//u;
const LIMITS = { maxDepth: 6, maxFiles: 100 };

function isSharedModule(file: string): boolean {
  return SHARED_MODULE.test(file.replaceAll('\\', '/'));
}

export function frameworkReachedThroughShared(
  source: string,
  filename: string,
): string | undefined {
  const entry = resolveModuleSpecifier(source, filename).path;
  if (entry === undefined || !isSharedModule(entry)) {
    return undefined;
  }
  function specifiersOf(file: string): readonly string[] {
    if (file === filename) {
      return [source];
    }
    return isSharedModule(file) ? moduleSourcesOf(file) : [];
  }
  for (const step of reachableModules(filename, specifiersOf, LIMITS)) {
    if (step.file === undefined) {
      return undefined;
    }
    const framework = specifiersOf(step.file).find((next) => UI_FRAMEWORK.test(next));
    if (framework !== undefined) {
      return framework;
    }
  }
  return undefined;
}

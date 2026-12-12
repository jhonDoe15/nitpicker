import path from 'node:path';
import { readLayout } from '../rules/typed/policy-views.mts';

export function productionModulePath(specifier: unknown, filename: string): string | undefined {
  if (typeof specifier !== 'string') {
    return undefined;
  }
  const resolved = specifier.startsWith('.')
    ? path.resolve(path.dirname(filename), specifier).replaceAll('\\', '/')
    : specifier;
  const projectRelative = readLayout().sourcePathOf(resolved);
  if (projectRelative === undefined) {
    return undefined;
  }
  return readLayout().isTestFile(projectRelative) ? undefined : resolved;
}

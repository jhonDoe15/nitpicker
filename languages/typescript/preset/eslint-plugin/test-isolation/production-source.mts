import path from 'node:path';
import { readLayout } from '../../head-policy.mts';

export function loadsProductionModule(specifier: string, filename: string): boolean {
  const resolved = specifier.startsWith('.')
    ? path.resolve(path.dirname(filename), specifier).replaceAll('\\', '/')
    : specifier;
  const projectRelative = readLayout().sourcePathOf(resolved);
  return projectRelative !== undefined && !readLayout().isTestFile(projectRelative);
}

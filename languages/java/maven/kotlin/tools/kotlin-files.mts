import { filesEndingWith } from '../../../../../shared/filesystem.mts';

export function kotlinFiles(roots: readonly string[]): string[] {
  return filesEndingWith(roots, '.kt');
}

export function lintedRoots({
  sourceRoots,
  testSourceRoots,
}: {
  readonly sourceRoots: readonly string[];
  readonly testSourceRoots?: readonly string[];
}): string[] {
  return [...new Set([...sourceRoots, ...(testSourceRoots ?? [])])];
}

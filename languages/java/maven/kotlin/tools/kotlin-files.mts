import { filesEndingWith } from '../../../../../shared/filesystem.mts';

const endingWith: (directories: readonly string[], extension: string) => string[] = filesEndingWith;

export function kotlinFiles(roots: readonly string[]): string[] {
  return endingWith(roots, '.kt');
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

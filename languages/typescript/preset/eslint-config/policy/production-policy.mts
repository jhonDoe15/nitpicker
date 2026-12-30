import path from 'node:path';

export type PolicyLayout = {
  readonly sourceGlobs: readonly string[];
  readonly testGlobs: readonly string[];
  readonly sourceTestDirectoryGlobs: readonly string[];
  readonly sourceRoots: readonly string[];
  readonly entryPoints?: readonly string[] | undefined;
};

export function configFileGlobsFor(layout: Pick<PolicyLayout, 'sourceRoots'>): string[] {
  return layout.sourceRoots.flatMap((root) => [
    path.posix.join(root, '**/*.config.*'),
    path.posix.join(root, '**/.*rc.*'),
  ]);
}

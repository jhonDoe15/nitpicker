import { readLayout } from '../../head-policy.mts';

export function productionLayout(): {
  readonly sourceGlobs: string[];
  readonly entryPoints: string[];
  readonly testIgnores: string[];
  readonly ignores: string[];
} {
  const layout = readLayout();
  const testIgnores = [...layout.sourceTestDirectoryGlobs, ...layout.testGlobs, '.stryker-tmp/**'];
  return {
    sourceGlobs: layout.sourceGlobs,
    entryPoints: layout.entryPoints,
    testIgnores,
    ignores: [...layout.excludedGlobs, ...testIgnores],
  };
}

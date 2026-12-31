import { globsMatcher } from '../../../../../../../shared/paths/glob.mts';
import { CODE_FILE } from '../../../../../../../shared/patterns/file-patterns.mts';
import type { Environment } from '../../../../../../../shared/processes/environment.mts';
import type { Layout } from '../../../../typed/head-policy.mts';
import { projectFilePaths } from '../../../../../../../shared/project-files/project-files.mts';

export type LoadingProject = {
  readonly projectRoot: string;
  readonly environment: Environment;
};

export type LoadingLayout = Pick<
  Layout,
  'isTestFile' | 'isExcluded' | 'isGeneratedPath' | 'excludedGlobs'
>;

const SKIPPED = new Set(['node_modules', '.git']);

export function projectCode(projectRoot: string, layout: LoadingLayout): string[] {
  const isExcluded = globsMatcher(layout.excludedGlobs);
  return projectFilePaths(projectRoot, {
    includeIgnored: false,
    skipDirectory: (_absolute, entry) => SKIPPED.has(entry.name),
  }).filter(
    (file) =>
      CODE_FILE.test(file) &&
      !layout.isExcluded(file) &&
      !layout.isGeneratedPath(file) &&
      !isExcluded(file),
  );
}

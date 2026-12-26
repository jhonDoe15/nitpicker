import path from 'node:path';
import { globsMatcher } from '../../../../../../../shared/paths/glob.mts';
import { CODE_FILE } from '../../../../../../../shared/patterns/file-patterns.mts';
import type { Environment } from '../../../../../../../shared/processes/environment.mts';
import type { Layout } from '../../../../typed/head-policy.mts';
import { projectFilesUnder } from '../../../../../../../shared/project-files/project-files.mts';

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
  return projectFilesUnder(projectRoot, {
    includeIgnored: false,
    skipDirectory: (_absolute, entry) => SKIPPED.has(entry.name),
  })
    .map((file) => path.relative(projectRoot, file).split(path.sep).join('/'))
    .filter(
      (file) =>
        CODE_FILE.test(file) &&
        !layout.isExcluded(file) &&
        !layout.isGeneratedPath(file) &&
        !isExcluded(file),
    );
}

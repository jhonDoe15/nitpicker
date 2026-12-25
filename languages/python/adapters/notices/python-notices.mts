import type { ChangeNotices } from '../../../../core/languages/language-entry.mts';
import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { testFileMatcher } from '../analysis/python-sources.mts';
import { detectSourceRoots } from '../../catalog/python-project.mts';
import { pythonOutsideRootsNotices } from './outside-roots-notice.mts';

function sourceRootsOf(projectRoot: string, declared: unknown): readonly string[] {
  return detectSourceRoots(projectRoot, Array.isArray(declared) ? declared.map(textOf) : undefined);
}

export function pythonNotices(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): ChangeNotices {
  return (changedFiles) =>
    pythonOutsideRootsNotices(changedFiles, {
      projectRoot,
      sourceRoots: sourceRootsOf(projectRoot, fieldOf(config.python, 'sourceRoots')),
      exclude: textsOf(fieldOf(headPolicy, 'exclude')),
      isTestFile: testFileMatcher(projectRoot),
    });
}

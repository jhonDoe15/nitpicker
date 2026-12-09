import type { ChangeNotices } from '../../../../core/languages/language-entry.mts';
import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { testFileMatcher } from '../analysis/python-sources.mts';
import { detectSourceRoots } from '../../catalog/python-project.mts';
import { type OutsideProject, pythonOutsideRootsNotices } from './outside-roots-notice.mts';

const outsideRoots: (
  changedFiles: readonly string[],
  options: OutsideProject,
) => readonly string[] = pythonOutsideRootsNotices;

function sourceRootsOf(projectRoot: string, declared: unknown): readonly string[] {
  return detectSourceRoots(projectRoot, Array.isArray(declared) ? declared.map(textOf) : undefined);
}

export function pythonNotices(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): ChangeNotices {
  return (changedFiles) =>
    outsideRoots(changedFiles, {
      projectRoot,
      sourceRoots: sourceRootsOf(projectRoot, fieldOf(config.python, 'sourceRoots')),
      exclude: textsOf(fieldOf(headPolicy, 'exclude')),
      isTestFile: testFileMatcher(projectRoot),
    });
}

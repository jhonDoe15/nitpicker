import path from 'node:path';
import {
  hasJvmSources,
  includedSourceBuilds,
  includesSubprojects,
} from '../../catalog/discovery/included-builds.mts';
import { NOT_CHECKED_PREFIX } from '../../../../core/diff/comparison/run-notes/run-notes.mts';
import { messageOf } from '../../../../shared/values/readers.mts';

const NO_JAVA_PROJECT = /Task 'nitpickerJava' not found|found no Gradle project that applies/u;

function joinedByItsFoldersAlone(projectRoot: string): boolean {
  return (
    includedSourceBuilds(projectRoot).length > 0 &&
    !includesSubprojects(projectRoot) &&
    !hasJvmSources(path.join(projectRoot, 'src'))
  );
}

export function unbuiltTopBuildNote(
  error: unknown,
  projectRoot: string,
  preset: string,
): { readonly tool: string; readonly message: string } | undefined {
  return NO_JAVA_PROJECT.test(messageOf(error)) && joinedByItsFoldersAlone(projectRoot)
    ? {
        tool: preset,
        message:
          `${NOT_CHECKED_PREFIX}the top Gradle build, since no project of it applies a Java or Kotlin ` +
          'plugin nitpicker can check. Java or Kotlin files outside its included builds are not checked.',
      }
    : undefined;
}

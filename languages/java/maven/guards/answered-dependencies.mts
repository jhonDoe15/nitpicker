import path from 'node:path';
import { classFiles } from '../../builds/class-file/class-file.mts';
import { mainClassFolders, type WithAnsweredSets } from '../compile-sets/answered-sets.mts';
import type { AnsweredDependency } from '../typed/maven-values.mts';

type DependencyModule = WithAnsweredSets & {
  readonly basedir: string;
  readonly pomFile: string;
  readonly outputDirectory: string;
  readonly declared: readonly AnsweredDependency[];
};

/** The dependency report in the shape the Gradle tasks write, whose reader finds out what is used. */
export function answeredDependencies({
  basedir,
  pomFile,
  declared,
  ...module
}: DependencyModule): Record<string, unknown> {
  const classDirectories = mainClassFolders(module);
  return {
    buildFile: path.relative(basedir, pomFile).split(path.sep).join('/'),
    analyzed: classDirectories.some((folder) => classFiles(folder).length > 0),
    classDirectories,
    declared: declared.map(({ archives, ...entry }) => ({
      ...entry,
      archives: archives.map((archive) => path.basename(archive)),
      archivePaths: archives,
    })),
  };
}

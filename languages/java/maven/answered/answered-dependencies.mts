import path from 'node:path';
import { classFiles } from '../../builds/class-file/class-file.mts';

export type AnsweredDependency = {
  readonly configuration: string;
  readonly group: string;
  readonly name: string;
  readonly archives: readonly string[];
};
type DependencyModule = {
  readonly basedir: string;
  readonly pomFile: string;
  readonly outputDirectory: string;
  readonly declared: readonly AnsweredDependency[];
};

/** The dependency report in the shape the Gradle tasks write, whose reader finds out what is used. */
export function answeredDependencies({
  basedir,
  pomFile,
  outputDirectory,
  declared,
}: DependencyModule): Record<string, unknown> {
  return {
    buildFile: path.relative(basedir, pomFile).split(path.sep).join('/'),
    analyzed: classFiles(outputDirectory).length > 0,
    classDirectories: [outputDirectory],
    declared: declared.map(({ archives, ...entry }) => ({
      ...entry,
      archives: archives.map((archive) => path.basename(archive)),
      archivePaths: archives,
    })),
  };
}

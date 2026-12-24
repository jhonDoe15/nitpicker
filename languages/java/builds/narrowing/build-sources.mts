import { readInside } from '../../../../shared/conventions/read-inside.mts';
import { optionalText } from '../../../../shared/values/readers.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { gradleSourceRoots } from './gradle-sources.mts';
import { mavenSourceRoots } from './maven-sources.mts';

function readText(projectRoot: string, file: string): string | undefined {
  return optionalText(callUntyped(readInside, projectRoot, file, 'utf8'));
}

export function readBuildRoots(projectRoot: string, files: readonly string[]): string[] {
  return [
    ...gradleSourceRoots(files, (file) => readText(projectRoot, file)),
    ...mavenSourceRoots(files, (file) => readText(projectRoot, file)),
  ];
}

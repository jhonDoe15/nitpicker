import { readFileSync } from 'node:fs';
import { moduleClasspaths, parseDependencyList } from '../configuration/maven-classpaths.mts';
import { dependencyFile } from '../quick/maven-build-arguments.mts';
import { listOf, textOf } from '../../../../shared/values/readers.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import {
  type Classpaths,
  type Dependency,
  type MavenModule,
  classpathsOf,
  dependencyOf,
} from '../typed/maven-values.mts';
import { runtimeModules, type Reactor } from './runtime-modules.mts';

export function readClasspaths(
  work: string,
  module: MavenModule,
  reactor: Reactor,
): Classpaths & { readonly dependencies: readonly Dependency[] } {
  const file = textOf(callUntyped(dependencyFile, work, module));
  const listed = parseDependencyList(readFileSync(file, 'utf8'));
  const dependencies = listOf(listed).map(dependencyOf);
  return {
    ...classpathsOf(callUntyped(moduleClasspaths, module, dependencies)),
    runtimeModules: runtimeModules(dependencies, reactor),
    dependencies,
  };
}

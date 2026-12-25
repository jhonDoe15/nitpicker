import { readFileSync } from 'node:fs';
import { moduleClasspaths, parseDependencyList } from '../configuration/maven-classpaths.mts';
import { dependencyFile } from '../quick/maven-build-arguments.mts';
import type { MavenModule, ResolvedClasspaths } from '../typed/maven-values.mts';
import { runtimeModules, type Reactor } from './runtime-modules.mts';

export function readClasspaths(
  work: string,
  module: MavenModule,
  reactor: Reactor,
): ResolvedClasspaths {
  const dependencies = parseDependencyList(readFileSync(dependencyFile(work, module), 'utf8'));
  return {
    ...moduleClasspaths(module, dependencies),
    runtimeModules: runtimeModules(dependencies, reactor),
    dependencies,
  };
}

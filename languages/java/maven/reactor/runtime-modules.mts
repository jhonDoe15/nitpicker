import path from 'node:path';
import { isInsideDirectory, realPath } from '../../../../shared/paths/contained-path.mts';
import type { Dependency, MavenModule } from '../typed/maven-values.mts';

export type Reactor = { readonly projectRoot: string; readonly built: readonly MavenModule[] };

const RUNTIME_SCOPES = new Set(['compile', 'runtime']);
const CLASS_PATH_TYPES = new Set(['jar', 'ejb', 'bundle', 'maven-plugin']);

function isBuiltBy({ basedir, buildDirectory }: MavenModule, file: string): boolean {
  const built = realPath(file);
  return [basedir, buildDirectory].some((folder) => isInsideDirectory(realPath(folder), built));
}

export function runtimeModules(
  dependencies: readonly Dependency[],
  { projectRoot, built }: Reactor,
): string[] {
  const byCoordinates = new Map(built.map((module) => [module.coordinates, module]));
  return dependencies
    .filter(
      ({ scope, type, classifier }) =>
        RUNTIME_SCOPES.has(scope) && CLASS_PATH_TYPES.has(type) && classifier === undefined,
    )
    .flatMap(({ groupId, artifactId, file }) => {
      const module = byCoordinates.get(`${groupId}:${artifactId}`);
      return module !== undefined && isBuiltBy(module, file) ? [module] : [];
    })
    .map(({ basedir }) => path.relative(projectRoot, basedir).replaceAll('\\', '/'));
}

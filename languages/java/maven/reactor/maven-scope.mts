import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import {
  affectedModules,
  type JavaModule,
} from '../../builds/change-scope/affected/affected-modules.mts';
import type { SourceFolders } from '../compile-sets/answered-sets.mts';

export type ScopeModule = {
  readonly coordinates: string;
  readonly basedir: string;
  readonly packaging: string;
  readonly requires: readonly string[];
  readonly sourceRoots?: readonly string[];
  readonly testSourceRoots?: readonly string[];
  readonly outsideSourceRoots?: readonly string[];
  readonly resourceRoots?: readonly string[];
  readonly answered?:
    | { readonly sets: readonly SourceFolders[]; readonly otherSets: readonly SourceFolders[] }
    | undefined;
};
type ScopeRequest<T extends ScopeModule> = {
  readonly modules: readonly T[];
  readonly projectRoot: string;
  readonly mavenRoot: string;
  readonly changedFiles: readonly string[] | undefined;
};
type Scope<T> = {
  readonly reported: readonly T[];
  readonly notAffected: string[];
  readonly selection: string[];
};

function posix(from: string, to: string): string {
  return path.relative(from, to).replaceAll('\\', '/') || '.';
}

function real(directory: string): string {
  return existsSync(directory) ? realpathSync.native(directory) : directory;
}

export function isInside(root: string, directory: string): boolean {
  const relative = path.relative(real(root), real(directory));
  return (
    relative === '' ||
    (relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative))
  );
}

function answeredFolders({ answered }: ScopeModule, list: keyof SourceFolders): string[] {
  return [...(answered?.sets ?? []), ...(answered?.otherSets ?? [])].flatMap((set) => set[list]);
}

function graphOf(modules: readonly ScopeModule[], projectRoot: string): JavaModule[] {
  const dirs = new Map(
    modules.map((module) => [module.coordinates, posix(projectRoot, module.basedir)]),
  );
  function relative({ basedir }: ScopeModule, folders: readonly string[]): string[] {
    return folders.map((folder) => posix(projectRoot, path.resolve(basedir, folder)));
  }
  return modules.map((module) => ({
    dir: posix(projectRoot, module.basedir),
    hasSources: module.packaging !== 'pom',
    sourceFolders: relative(module, [
      ...(module.sourceRoots ?? []),
      ...(module.testSourceRoots ?? []),
      ...(module.outsideSourceRoots ?? []),
      ...answeredFolders(module, 'sourceRoots'),
    ]),
    resourceFolders: relative(module, [
      ...(module.resourceRoots ?? []),
      ...answeredFolders(module, 'resourceRoots'),
    ]),
    requires: module.requires.flatMap((coordinates) => {
      const dir = dirs.get(coordinates);
      return dir === undefined ? [] : [dir];
    }),
  }));
}

export function mavenScope<T extends ScopeModule>({
  modules,
  projectRoot,
  mavenRoot,
  changedFiles,
}: ScopeRequest<T>): Scope<T> {
  const own = modules.filter((module) => isInside(projectRoot, module.basedir));
  const affected = affectedModules({ modules: graphOf(modules, projectRoot), changedFiles });
  const picked =
    affected === undefined
      ? own
      : own.filter((module) => affected.has(posix(projectRoot, module.basedir)));
  const reported = picked.some((module) => module.packaging !== 'pom') ? picked : own;
  return {
    reported,
    notAffected: own
      .filter((module) => !reported.includes(module) && module.packaging !== 'pom')
      .map((module) => posix(projectRoot, module.basedir)),
    selection:
      reported.length === modules.length
        ? []
        : ['-pl', reported.map((module) => posix(mavenRoot, module.basedir)).join(','), '-am'],
  };
}

/**
 * Whether a run holds the whole reactor: every module that builds classes was reported and
 * checked, none left out by the project folder or the affected-module scope, and none failed.
 * Facts about the whole build, such as which code runs only at startup, hold only for such a run.
 */
export function holdsWholeReactor<T extends { readonly packaging: string }>(run: {
  readonly reactor: readonly T[];
  readonly checked: readonly T[];
}): boolean {
  return run.reactor
    .filter((module) => module.packaging !== 'pom')
    .every((module) => run.checked.includes(module));
}

export function missesUsers({
  reactor,
  failed,
  projectRoot,
}: {
  readonly reactor: readonly { readonly packaging: string; readonly basedir: string }[];
  readonly failed: number;
  readonly projectRoot: string;
}): boolean {
  return (
    failed > 0 ||
    reactor.some((module) => module.packaging !== 'pom' && !isInside(projectRoot, module.basedir))
  );
}

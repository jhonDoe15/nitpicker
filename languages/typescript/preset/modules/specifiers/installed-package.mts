import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { chainOf, parentDirectory } from '../../../../../shared/traversal.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { cachedValue } from '../../../../../shared/values/caching/cached-value.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';

const INSTALLED = 'node_modules';

type Surroundings = {
  readonly modules: readonly string[];
  readonly packages: readonly string[];
  readonly linked: Map<string, boolean>;
};

const surroundings = new Map<string, Surroundings>();
const NOTHING: Surroundings = { modules: [], packages: [], linked: new Map() };

function manifestName(directory: string): string | undefined {
  const manifest = path.join(directory, 'package.json');
  const name = existsSync(manifest)
    ? valueOr(() => fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'name'), undefined)
    : undefined;
  return typeof name === 'string' ? name : undefined;
}

function surroundingsIn(directory: string, outer: Surroundings): Surroundings {
  const modules = path.join(directory, INSTALLED);
  const name = manifestName(directory);
  const installs = existsSync(modules);
  return name === undefined && !installs
    ? outer
    : {
        modules: installs ? [modules, ...outer.modules] : outer.modules,
        packages: name === undefined ? outer.packages : [name, ...outer.packages],
        linked: new Map(),
      };
}

function unknownParent(directory: string): string | undefined {
  return surroundings.has(directory) ? undefined : parentDirectory(directory);
}

function surroundingsOf(directory: string): Surroundings {
  return chainOf(directory, unknownParent).reduceRight(
    (outer, folder) => cachedValue(surroundings, folder, () => surroundingsIn(folder, outer)),
    NOTHING,
  );
}

function leavesModules(folder: string): boolean {
  return existsSync(folder) && !realpathSync(folder).split(path.sep).includes(INSTALLED);
}

/** Whether every file a package name can resolve to from a folder is installed, so none is a source of the project. */
export function isInstalledPackage(name: string, directory: string): boolean {
  const { modules, packages, linked } = surroundingsOf(directory);
  const isLinked = cachedValue(
    linked,
    name,
    () =>
      packages.includes(name) ||
      modules.some((folder) => leavesModules(path.join(folder, ...name.split('/')))),
  );
  return !isLinked;
}

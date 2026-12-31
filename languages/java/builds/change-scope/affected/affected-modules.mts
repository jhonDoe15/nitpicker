import { textsOf } from '../../../../../shared/values/readers.mts';

const SOURCE_ROOT = /^src\//u;
const ROOT = '.';

export type JavaModule = {
  readonly dir: string;
  readonly hasSources: boolean;
  readonly requires: readonly string[];
  /** The source folders of the module, which can lie in another module's folder. */
  readonly sourceFolders?: readonly string[];
  /** Its resource folders; undefined when the build tool doesn't list every folder the module reads. */
  readonly resourceFolders?: readonly string[];
};

function ownerOf(file: string, modules: readonly JavaModule[]): JavaModule | undefined {
  const inside = modules
    .filter((module) => module.dir !== ROOT && file.startsWith(`${module.dir}/`))
    .sort((left, right) => right.dir.length - left.dir.length);
  if (inside.length > 0) {
    return inside[0];
  }
  const root = modules.find((module) => module.dir === ROOT);
  return root?.hasSources === true && SOURCE_ROOT.test(file) ? root : undefined;
}

function holds(folder: string, file: string): boolean {
  return folder === ROOT || file.startsWith(`${folder}/`);
}

function reads(folders: readonly string[] | undefined, file: string): boolean {
  return folders?.some((folder) => holds(folder, file)) === true;
}

function readersOf(file: string, modules: readonly JavaModule[]): readonly JavaModule[] {
  function isBroad(folder: string, own: string): boolean {
    return (
      folder === ROOT ||
      modules.some(({ dir }) => dir !== own && (dir === folder || holds(folder, dir)))
    );
  }
  const readers = modules.filter(({ dir, sourceFolders = [], resourceFolders = [] }) =>
    reads(
      [...sourceFolders, ...resourceFolders].filter((folder) => !isBroad(folder, dir)),
      file,
    ),
  );
  const owner = ownerOf(file, modules);
  return owner === undefined
    ? readers.filter(({ resourceFolders }) => resourceFolders !== undefined)
    : [owner, ...readers, ...modules.filter((module) => reads(module.sourceFolders, file))];
}

function dependentsOf(modules: readonly JavaModule[]): Map<string, string[]> {
  const dependents = new Map<string, string[]>(modules.map((module) => [module.dir, []]));
  for (const module of modules) {
    for (const required of module.requires) {
      dependents.get(required)?.push(module.dir);
    }
  }
  return dependents;
}

export function affectedModules({
  modules,
  changedFiles,
}: {
  readonly modules: readonly JavaModule[];
  readonly changedFiles: readonly string[] | undefined;
}): Set<string> | undefined {
  if (changedFiles === undefined || changedFiles.length === 0) {
    return undefined;
  }
  const readers = changedFiles.map((file) => readersOf(file, modules));
  if (readers.some((found) => found.length === 0)) {
    return undefined;
  }
  const dependents = dependentsOf(modules);
  const affected = new Set(readers.flat().map(({ dir }) => dir));
  for (const dir of affected) {
    for (const dependent of textsOf(dependents.get(dir))) {
      affected.add(dependent);
    }
  }
  return affected;
}

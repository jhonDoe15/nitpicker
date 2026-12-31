import { textsOf } from '../../../../../shared/values/readers.mts';

const SOURCE_ROOT = /^src\//u;
const ROOT = '.';

export type JavaModule = {
  readonly dir: string;
  readonly hasSources: boolean;
  readonly requires: readonly string[];
  /** The folders whose files the module reads, which can lie in another module's folder. */
  readonly folders?: readonly string[] | undefined;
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

function readersOf(file: string, modules: readonly JavaModule[]): readonly JavaModule[] {
  const owner = ownerOf(file, modules);
  const sharing = modules.filter(({ dir, folders = [] }) =>
    folders.some((folder) => !holds(dir, folder) && folder !== dir && holds(folder, file)),
  );
  if (owner === undefined || sharing.includes(owner)) {
    return sharing;
  }
  const isRead = owner.folders?.some((folder) => holds(folder, file)) === true;
  return sharing.length === 0 || isRead ? [owner, ...sharing] : sharing;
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

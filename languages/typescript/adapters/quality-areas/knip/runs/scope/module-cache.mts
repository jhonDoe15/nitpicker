import { createRequire } from 'node:module';
import path from 'node:path';

type ModuleCache = NodeJS.Dict<NodeJS.Module>;

export type KeptModules = { readonly files: ReadonlySet<string>; readonly folder: string };

const cache: ModuleCache = createRequire(import.meta.url).cache;

export function loadedModules(): [string, NodeJS.Module][] {
  return Object.entries(cache).filter(
    (entry): entry is [string, NodeJS.Module] => entry[1] !== undefined,
  );
}

function takenOut({ files, folder }: KeptModules): Record<string, NodeJS.Module> {
  const taken: Record<string, NodeJS.Module> = {};
  for (const [file, loaded] of loadedModules()) {
    if (!(files.has(file) || file.startsWith(folder + path.sep))) {
      taken[file] = loaded;
      Reflect.deleteProperty(cache, file);
    }
  }
  return taken;
}

export function loadedModuleFiles(): ReadonlySet<string> {
  return new Set(Object.keys(cache));
}

export async function withFreshModules<Result>(
  kept: KeptModules,
  work: () => Promise<Result>,
): Promise<Result> {
  const before = takenOut(kept);
  try {
    return await work();
  } finally {
    takenOut(kept);
    Object.assign(cache, before);
  }
}

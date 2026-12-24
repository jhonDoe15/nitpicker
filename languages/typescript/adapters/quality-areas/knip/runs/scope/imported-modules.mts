import { realpathSync } from 'node:fs';
import nodeModule from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { types } from 'node:util';
import { loadedModules } from './module-cache.mts';

type ImportScope = {
  readonly folder: string;
  readonly ownFolders: readonly string[];
};

type ImportWatch = {
  readonly keptModules: () => boolean;
  readonly stop: () => void;
};

const PACKAGE_FOLDER =
  /^(?<folder>.*[/\\]node_modules[/\\](?<name>(?:@[^/\\]+[/\\])?[^/\\]+))[/\\]/u;
const STATELESS_PACKAGE = /^(?:vite|vitest|@(?:vitejs|vitest)[/\\].+)$/u;

const statelessModules = new Set<string>();

function isInside(file: string, folder: string): boolean {
  return file.startsWith(folder + path.sep);
}

function fileOf(url: string): string {
  return url.startsWith('file:') ? fileURLToPath(url) : url;
}

function noteStateless(file: string, parent: string): void {
  const name = PACKAGE_FOLDER.exec(file)?.groups?.['name'] ?? '';
  if (STATELESS_PACKAGE.test(name) || statelessModules.has(parent)) {
    statelessModules.add(file);
  }
}

export function canWatchImports(): boolean {
  return typeof nodeModule.registerHooks === 'function';
}

export async function withPackageFolders<Result>(
  load: () => Promise<Result>,
): Promise<{ readonly loaded: Result; readonly folders: readonly string[] }> {
  const folders = new Set<string>();
  const hooks = nodeModule.registerHooks({
    resolve: (specifier, context, nextResolve) => {
      const resolved = nextResolve(specifier, context);
      const folder = PACKAGE_FOLDER.exec(fileOf(resolved.url))?.groups?.['folder'];
      if (folder !== undefined) {
        folders.add(folder);
      }
      return resolved;
    },
  });
  try {
    return { loaded: await load(), folders: [...folders] };
  } finally {
    hooks.deregister();
  }
}

export function watchedImports({ folder, ownFolders }: ImportScope): ImportWatch {
  const own = ownFolders.map((item) => realpathSync(item));
  const configs = new Set<string>();
  const kept = new Set<string>();

  function isOwn(file: string): boolean {
    return own.some((item) => isInside(file, item));
  }

  const hooks = nodeModule.registerHooks({
    resolve: (specifier, context, nextResolve) => {
      const resolved = nextResolve(specifier, context);
      const file = fileOf(resolved.url);
      const parent = fileOf(String(context.parentURL));
      noteStateless(file, parent);
      if (isInside(file, folder) && isOwn(parent)) {
        configs.add(file);
      }
      return resolved;
    },
    load: (url, context, nextLoad) => {
      const loaded = nextLoad(url, context);
      const isEsModule = loaded.format?.startsWith('module') === true;
      const isImported = context.conditions.includes('import') && loaded.format !== 'builtin';
      const file = fileOf(url);
      if (isEsModule || (isImported && !configs.has(file))) {
        kept.add(file);
      }
      return loaded;
    },
  });
  return {
    keptModules: () =>
      [...kept, ...requiredEsModules()].some(
        (file) => !(isOwn(file) || statelessModules.has(file)),
      ),
    stop: () => {
      configs.clear();
      hooks.deregister();
    },
  };
}

function requiredEsModules(): string[] {
  return loadedModules()
    .filter(([, loaded]) => types.isModuleNamespaceObject(loaded.exports))
    .map(([file]) => file);
}

import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { fieldOf, fieldsOf } from '../../../../../../../shared/values/readers.mts';
import { withPackageFolders } from './imported-modules.mts';
import { type KeptModules, loadedModuleFiles } from './module-cache.mts';

type Step = (...values: readonly unknown[]) => Promise<unknown>;

export type Knip = { readonly createOptions: Step; readonly run: Step };

export type HostedKnip = Knip & {
  readonly kept: KeptModules;
  readonly packageFolders: readonly string[];
  readonly startPackage: (folder: string) => Promise<void>;
};

type Loader = { import: unknown; readonly options: unknown };

function isStep(value: unknown): value is Step {
  return typeof value === 'function';
}

function isLoader(value: unknown): value is Loader {
  return typeof value === 'function' && 'import' in value && 'options' in value;
}

async function moduleOf(dist: string, file: string): Promise<unknown> {
  const loaded: unknown = await import(pathToFileURL(path.join(dist, file)).href);
  return loaded;
}

async function stepOf(dist: string, file: string, name: string): Promise<Step> {
  const step = fieldOf(await moduleOf(dist, file), name);
  if (!isStep(step)) {
    throw new TypeError(`knip has no ${name} in ${file}`);
  }
  return step;
}

function loaderOf(value: unknown): Loader {
  if (!isLoader(value)) {
    throw new TypeError('knip has no config loader of the expected shape');
  }
  return value;
}

export async function loadedKnip(dist: string): Promise<Knip> {
  return {
    createOptions: await stepOf(dist, 'util/create-options.js', 'createOptions'),
    run: await stepOf(dist, 'run.js', 'run'),
  };
}

export async function hostedKnip(dist: string): Promise<HostedKnip> {
  const before = loadedModuleFiles();
  const { loaded: knip, folders } = await withPackageFolders(() => loadedKnip(dist));
  const forgetResolutions = [
    await stepOf(dist, 'util/resolve.js', 'clearResolverCache'),
    await stepOf(dist, 'typescript/resolve-module-names.js', 'clearModuleResolutionCaches'),
  ];
  const shared = loaderOf(fieldOf(await moduleOf(dist, 'util/jiti.js'), 'jiti'));
  const { alias, tsconfigPaths } = fieldsOf(shared.options);
  const requireOfKnip = createRequire(path.join(dist, 'util', 'jiti.js'));
  const createLoader: unknown = requireOfKnip('jiti');
  if (!isStep(createLoader)) {
    throw new TypeError("knip's jiti does not export a function");
  }
  const files = new Set([...loadedModuleFiles()].filter((file) => !before.has(file)));
  return {
    ...knip,
    packageFolders: folders,
    kept: { files, folder: path.dirname(path.dirname(requireOfKnip.resolve('jiti'))) },
    startPackage: async (folder) => {
      for (const forget of forgetResolutions) {
        await forget();
      }
      shared.import = loaderOf(createLoader(folder, { alias, tsconfigPaths })).import;
    },
  };
}

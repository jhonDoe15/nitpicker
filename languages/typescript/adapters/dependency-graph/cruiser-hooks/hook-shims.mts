import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';

type Shim = {
  readonly module: string;
  readonly original: string;
  readonly imports: string;
  readonly body: string;
  readonly siblings?: readonly (readonly [string, string])[];
};

const MERGE_MANIFESTS = 'merge-manifests';
const ENGINE_HOOKS = '../engine-extract/engine-hooks';
const ENGINE_MODULES = '../engine-modules/module-walk';
const ENGINE_RULES = '../engine-rules/analyze-modules';
const KEPT_VALIDATION = '../graph-entry/kept-validation';
const ORIGINAL_NAMESPACE = '* as original';
const DEFAULT_ORIGINAL = 'original';

const SHIMS: ReadonlyMap<string, Shim> = new Map([
  [
    'extract-dependencies',
    {
      module: 'extract-dependencies',
      original: DEFAULT_ORIGINAL,
      imports: 'isolatedExtract',
      body: 'export default isolatedExtract(original);',
    },
  ],
  [
    'typescript-wrap',
    {
      module: 'typescript-wrap',
      original: DEFAULT_ORIGINAL,
      imports: 'withInputFileName',
      body: 'export default (flavor) => withInputFileName(original(flavor), flavor);',
    },
  ],
  [
    'get-manifest',
    {
      module: MERGE_MANIFESTS,
      original: ORIGINAL_NAMESPACE,
      imports: 'normalizedManifest',
      body: [
        'export const getManifest = (...parameters) =>',
        '  normalizedManifest(original.getManifest(...parameters));',
        'export const clearCache = () => original.clearCache();',
      ].join('\n'),
    },
  ],
  [
    MERGE_MANIFESTS,
    {
      module: MERGE_MANIFESTS,
      original: DEFAULT_ORIGINAL,
      imports: 'normalizedManifest',
      body: 'export default (closest, further) =>\n  original(normalizedManifest(closest), normalizedManifest(further));',
    },
  ],
  [
    'gather-initial-sources',
    {
      module: ENGINE_HOOKS,
      original: DEFAULT_ORIGINAL,
      imports: 'withEngineSources',
      body: 'export default withEngineSources(original);',
    },
  ],
  [
    'tsc-extract',
    {
      module: ENGINE_HOOKS,
      original: ORIGINAL_NAMESPACE,
      imports: 'withEngineTypeScriptExtract',
      body: [
        'export const shouldUse = original.shouldUse;',
        'export const extract = withEngineTypeScriptExtract(original.extract);',
      ].join('\n'),
    },
  ],
  [
    'resolve',
    {
      module: ENGINE_HOOKS,
      original: ORIGINAL_NAMESPACE,
      imports: 'withEngineResolve',
      body: [
        'export const resolve = withEngineResolve(original.resolve);',
        'export const clearCache = () => original.clearCache();',
      ].join('\n'),
    },
  ],
  [
    'acorn-extract',
    {
      module: ENGINE_HOOKS,
      original: ORIGINAL_NAMESPACE,
      imports: 'withEngineJavaScriptExtract',
      body: 'export const extract = withEngineJavaScriptExtract(original.extract);',
    },
  ],
  [
    'extract-index',
    {
      module: ENGINE_MODULES,
      original: DEFAULT_ORIGINAL,
      imports: 'withEngineModules',
      siblings: [
        ['gather', './gather-initial-sources.mjs'],
        ['getDependencies', './extract-dependencies.mjs'],
        ['resolve', './resolve/index.mjs'],
        ['clearCaches', './clear-caches.mjs'],
      ],
      body: [
        'export default withEngineModules(original,',
        '  { gather, getDependencies, resolve, clearCaches, environment: process.env,',
        '    plugAndPlay: process.versions.pnp !== undefined });',
      ].join('\n'),
    },
  ],
  [
    'assert-validity',
    {
      module: KEPT_VALIDATION,
      original: DEFAULT_ORIGINAL,
      imports: 'withKeptValidation',
      body: 'export default withKeptValidation(original, { validator: ORIGINAL_URL, environment: process.env });',
    },
  ],
  [
    'analyze-modules',
    {
      module: ENGINE_RULES,
      original: DEFAULT_ORIGINAL,
      imports: 'withEngineAnalysis',
      body: 'export default withEngineAnalysis(original, process.env);',
    },
  ],
]);

function siblingImport([name, relative]: readonly [string, string], originalUrl: string): string {
  const sibling = URL.parse(relative, originalUrl);

  if (sibling === null) {
    throw new TypeError(`Cannot place ${relative} next to ${originalUrl}`);
  }

  return `import ${name} from ${JSON.stringify(sibling.href)};`;
}

function siblingImports(shim: Shim, originalUrl: string): string[] {
  return (shim.siblings ?? []).map((sibling) => siblingImport(sibling, originalUrl));
}

function replacementModule(name: string): string {
  return checkoutModuleUrl(pathToFileURL(path.join(import.meta.dirname, `${name}.mjs`))).href;
}

export function shimUrl(name: string, originalUrl: string): string | undefined {
  const shim = SHIMS.get(name);

  if (shim === undefined) {
    return undefined;
  }

  const source = [
    `import ${shim.original} from ${JSON.stringify(originalUrl)};`,
    `import { ${shim.imports} } from ${JSON.stringify(replacementModule(shim.module))};`,
    ...siblingImports(shim, originalUrl),
    shim.body.replace('ORIGINAL_URL', () => JSON.stringify(originalUrl)),
    '',
  ].join('\n');

  return `data:text/javascript,${encodeURIComponent(source)}`;
}

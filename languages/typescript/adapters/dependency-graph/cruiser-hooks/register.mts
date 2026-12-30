import nodeModule, { type ResolveFnOutput, type ResolveHookContext } from 'node:module';
import { fileURLToPath } from 'node:url';
import { isMainThread } from 'node:worker_threads';
import { shimUrl } from './hook-shims.mts';

type NextResolve = (specifier: string, context?: Partial<ResolveHookContext>) => ResolveFnOutput;

const PACKAGE_SOURCE = '/node_modules/dependency-cruiser/src/';
const TRY_IMPORT = `${PACKAGE_SOURCE}utl/try-import.mjs`;
const COMMON_JS_FILE = /\.c?js$/u;

const REPLACEMENTS: ReadonlyMap<string, string> = new Map([
  ['extract/index.mjs ./extract-dependencies.mjs', 'extract-dependencies'],
  ['config-utl/extract-ts-config.mjs #utl/try-import.mjs', 'config-typescript'],
  ['extract/transpile/index.mjs ./typescript-wrap.mjs', 'typescript-wrap'],
  ['extract/resolve/index.mjs ./get-manifest.mjs', 'get-manifest'],
  ['extract/resolve/get-manifest.mjs ./merge-manifests.mjs', 'merge-manifests'],
  ['extract/index.mjs ./gather-initial-sources.mjs', 'gather-initial-sources'],
  ['extract/extract-dependencies.mjs ./tsc/extract.mjs', 'tsc-extract'],
  ['extract/resolve/resolve-cjs.mjs ./resolve.mjs', 'resolve'],
  ['extract/extract-dependencies.mjs ./acorn/extract.mjs', 'acorn-extract'],
  ['main/cruise.mjs #extract/index.mjs', 'extract-index'],
  ['analyze/index.mjs ./analyze-modules.mjs', 'analyze-modules'],
]);

function replacementFor(specifier: string, parentUrl: string | undefined): string | undefined {
  const at = parentUrl?.lastIndexOf(PACKAGE_SOURCE) ?? -1;

  if (parentUrl === undefined || at < 0) {
    return undefined;
  }

  const name = REPLACEMENTS.get(`${parentUrl.slice(at + PACKAGE_SOURCE.length)} ${specifier}`);

  const original = specifier.startsWith('#')
    ? URL.parse(specifier.slice(1), parentUrl.slice(0, at + PACKAGE_SOURCE.length))
    : URL.parse(specifier, parentUrl);

  return name === undefined || original === null ? undefined : shimUrl(name, original.href);
}

function requiredSource(url: string): string {
  const file = JSON.stringify(fileURLToPath(url));

  return [
    "import { createRequire } from 'node:module';",
    `export default createRequire(${file})(${file});`,
    '',
  ].join('\n');
}

export function requiredTypeScript(resolved: ResolveFnOutput): ResolveFnOutput {
  const { url } = resolved;

  if (!url.startsWith('file:') || !COMMON_JS_FILE.test(url) || resolved.format === 'module') {
    return resolved;
  }

  return { url: `data:text/javascript,${encodeURIComponent(requiredSource(url))}` };
}

function isTypeScriptImport(specifier: string, parentUrl: string | undefined): boolean {
  return (
    specifier === 'typescript' &&
    parentUrl?.endsWith(TRY_IMPORT) === true &&
    process.versions['pnp'] === undefined
  );
}

export function resolve(
  specifier: string,
  context: ResolveHookContext,
  nextResolve: NextResolve,
): ResolveFnOutput {
  const url = replacementFor(specifier, context.parentURL);

  if (url !== undefined) {
    return { url, shortCircuit: true };
  }

  const resolved = nextResolve(specifier, context);

  return isTypeScriptImport(specifier, context.parentURL) && typeof resolved.url === 'string'
    ? requiredTypeScript(resolved)
    : resolved;
}

type HookRegistry = {
  readonly registerHooks?: typeof nodeModule.registerHooks | undefined;
  readonly register: (url: string) => void;
};

export function installResolveHook(
  registry: HookRegistry,
  thread: { readonly isMainThread: boolean },
): void {
  if (typeof registry.registerHooks === 'function') {
    registry.registerHooks({ resolve });
  } else if (thread.isMainThread) {
    registry.register(import.meta.url);
  }
}

installResolveHook(nodeModule, { isMainThread });

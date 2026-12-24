import { createRequire, findPackageJSON } from 'node:module';
import path from 'node:path';
import { shippedCompilerManifest } from '../../../core/tooling/compilers/shipped-compiler.mts';
import {
  drivesApi,
  errorCode,
  hasJavaScriptApi,
  packageHasJavaScriptApi,
  redirectTypeScriptApi,
  supportsRedirect,
} from './api-redirect.mts';

function resolvedTypeScript(resolve: (id: string) => string): string | undefined {
  try {
    return resolve('typescript');
  } catch (error) {
    if (errorCode(error) === 'MODULE_NOT_FOUND') {
      return undefined;
    }
    throw error;
  }
}

function installedTypeScriptRoot(): string | undefined {
  try {
    const packageFile = findPackageJSON('typescript', import.meta.url);
    return packageFile === undefined ? undefined : path.dirname(packageFile);
  } catch (error) {
    if (errorCode(error) === 'ERR_MODULE_NOT_FOUND') {
      return undefined;
    }
    throw error;
  }
}

export type SelectedTypeScriptApi = { file: string; bundled: boolean };

const BUNDLED_API = 'typescript-js-api';

function ownResolve(id: string): string {
  const packageRoot = path.resolve(import.meta.dirname, '../../..');
  const shipped = id === BUNDLED_API ? shippedCompilerManifest(id, packageRoot) : undefined;
  return shipped === undefined
    ? createRequire(import.meta.url).resolve(id)
    : path.join(path.dirname(shipped), 'lib/typescript.js');
}

export function selectTypeScriptApi(
  resolve: (id: string) => string = ownResolve,
  installedRoot: string | undefined = installedTypeScriptRoot(),
): SelectedTypeScriptApi {
  const resolved = resolvedTypeScript(resolve);
  return resolved !== undefined &&
    (supportsRedirect() ? drivesApi(resolved) : hasJavaScriptApi(resolved)) &&
    installedRoot !== undefined &&
    packageHasJavaScriptApi(installedRoot)
    ? { file: resolved, bundled: false }
    : { file: resolve(BUNDLED_API), bundled: true };
}

export function redirectToBundledTypeScriptApi(
  environment: Readonly<NodeJS.ProcessEnv>,
  selected: SelectedTypeScriptApi = selectTypeScriptApi(),
): Readonly<NodeJS.ProcessEnv> {
  return selected.bundled
    ? {
        NODE_OPTIONS: redirectTypeScriptApi(
          path.dirname(path.dirname(selected.file)),
          environment['NODE_OPTIONS'],
        ),
      }
    : {};
}

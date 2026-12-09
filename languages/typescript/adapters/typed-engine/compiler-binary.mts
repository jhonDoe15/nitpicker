import { createRequire } from 'node:module';
import path from 'node:path';
import { isToolInstalled, resolveTool } from '../../../../core/tooling/tool-resolution.mts';
import type { ToolOptions } from '../../../../core/tooling/typed/tool-types.mts';
import { isFile } from '../../../../shared/filesystem.mts';
import { textsOf } from '../../../../shared/values/readers.mts';

const API_PACKAGE = '@typescript/native';
const COMPILER = process.platform === 'win32' ? 'tsc.exe' : 'tsc';
const PLATFORM_PACKAGE = `@typescript/typescript-${process.platform}-${process.arch}`;

export type CompilerRoots = { readonly apiRoot?: string; readonly tool?: ToolOptions };

function installedApiRoot(tool: ToolOptions | undefined): string | undefined {
  return isToolInstalled(API_PACKAGE, tool) ? resolveTool(API_PACKAGE, tool).root : undefined;
}

export function nativeCompilerPath(roots?: CompilerRoots): string | undefined {
  const apiRoot = roots?.apiRoot ?? installedApiRoot(roots?.tool);
  if (apiRoot === undefined) {
    return undefined;
  }
  const folders = createRequire(path.join(apiRoot, 'package.json')).resolve.paths(PLATFORM_PACKAGE);
  return textsOf(folders)
    .map((folder) => path.join(folder, PLATFORM_PACKAGE, 'lib', COMPILER))
    .find(isFile);
}

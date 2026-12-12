import { realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import {
  isToolInstalled,
  PACKAGE_ROOT,
  resolveTool,
} from '../../../../core/tooling/tool-resolution.mts';
import type { ToolOptions } from '../../../../core/tooling/typed/tool-types.mts';
import { isFile } from '../../../../shared/filesystem.mts';
import { readHeadPolicyFile } from '../../../../shared/head-policy.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';

export type TypeScriptCompiler = 'tsgo' | 'tsrs';

const API_PACKAGE = '@typescript/native';
const WINDOWS = process.platform === 'win32';
const COMPILER = WINDOWS ? 'tsc.exe' : 'tsc';
const PLATFORM_PACKAGE = `@typescript/typescript-${process.platform}-${process.arch}`;
const TSRS_PACKAGE = 'tsrs';
export const TSRS_VERSION = '7.1.0-rc.3';
const TSRS_EXECUTABLE = WINDOWS ? 'tsrs.exe' : 'tsrs';
const TSRS_OVERRIDE = 'TSRS_BINARY';

export type CompilerRoots = {
  readonly apiRoot?: string;
  readonly tool?: ToolOptions;
  readonly compiler?: TypeScriptCompiler;
  readonly environment?: Environment;
};

export function configuredCompiler(environment: Environment): TypeScriptCompiler {
  const tools = fieldOf(readHeadPolicyFile(environment), 'tools');
  return fieldOf(fieldOf(tools, 'typescript'), 'compiler') === 'tsrs' ? 'tsrs' : 'tsgo';
}

function installedApiRoot(tool: ToolOptions | undefined): string | undefined {
  return isToolInstalled(API_PACKAGE, tool) ? resolveTool(API_PACKAGE, tool).root : undefined;
}

function installedIn(searchFrom: string, name: string, file: string): string | undefined {
  const folders = createRequire(path.join(searchFrom, 'package.json')).resolve.paths(name);
  return textsOf(folders)
    .map((folder) => path.join(folder, name, file))
    .find(isFile);
}

function hasGlibc(): boolean {
  const header = fieldOf(process.report.getReport(), 'header');
  return fieldOf(header, 'glibcVersionRuntime') !== undefined;
}

function libcSuffix(platform: string): string {
  if (platform !== 'linux') {
    return '';
  }
  return hasGlibc() ? '-gnu' : '-musl';
}

export function tsrsPlatformPackage(platform: string = process.platform): string {
  return `@tsrs/${platform}-${process.arch}${libcSuffix(platform)}`;
}

function tsrsCompilerPath(searchFrom: string, environment: Environment): string | undefined {
  const override = environment[TSRS_OVERRIDE];
  if (override !== undefined && override !== '') {
    return isFile(override) ? override : undefined;
  }
  const manifest = installedIn(searchFrom, TSRS_PACKAGE, 'package.json');
  return manifest === undefined
    ? undefined
    : installedIn(path.dirname(realpathSync(manifest)), tsrsPlatformPackage(), TSRS_EXECUTABLE);
}

function tsrsCompilerFor(roots: CompilerRoots): string | undefined {
  const searchFrom = roots.apiRoot ?? roots.tool?.packageRoot ?? PACKAGE_ROOT;
  return tsrsCompilerPath(searchFrom, roots.environment ?? {});
}

export function nativeCompilerPath(roots?: CompilerRoots): string | undefined {
  if (roots?.compiler === 'tsrs') {
    return tsrsCompilerFor(roots);
  }
  const apiRoot = roots?.apiRoot ?? installedApiRoot(roots?.tool);
  return apiRoot === undefined
    ? undefined
    : installedIn(apiRoot, PLATFORM_PACKAGE, `lib/${COMPILER}`);
}

import { readFileSync, realpathSync, statSync } from 'node:fs';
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
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { type Libc, libcOfProcess } from '../../../../core/tooling/native-binary/libc/libc.mts';
import { fetchedBuild } from '../../../../core/tooling/native-binary/static-build.mts';
import { noteTsrsReplacedByTsgo, resolveTsrs, tsrsPackages } from './tsrs/tsrs-build.mts';
import type { TsrsResolution } from './tsrs/tsrs-build.mts';

export type TypeScriptCompiler = 'tsgo' | 'tsrs';

const PACKAGE_MANIFEST = 'package.json';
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

export function compilerSetting(policy: unknown): TypeScriptCompiler | undefined {
  const named = fieldOf(fieldOf(fieldOf(policy, 'tools'), 'typescript'), 'compiler');
  return named === 'tsrs' || named === 'tsgo' ? named : undefined;
}

export function compilerOf(policy: unknown, environment: Environment): TypeScriptCompiler {
  const named = compilerSetting(policy);
  if (named !== undefined) {
    return named;
  }
  const resolution = tsrsResolution(PACKAGE_ROOT, environment);
  if (resolution.file !== undefined) {
    return 'tsrs';
  }
  noteTsrsReplacedByTsgo(resolution);
  return 'tsgo';
}

export function configuredCompiler(environment: Environment): TypeScriptCompiler {
  return compilerOf(readHeadPolicyFile(environment), environment);
}

function installedApiRoot(tool: ToolOptions | undefined): string | undefined {
  return isToolInstalled(API_PACKAGE, tool) ? resolveTool(API_PACKAGE, tool).root : undefined;
}

function installedIn(searchFrom: string, name: string, file: string): string | undefined {
  const folders = createRequire(path.join(searchFrom, PACKAGE_MANIFEST)).resolve.paths(name);
  return textsOf(folders)
    .map((folder) => path.join(folder, name, file))
    .find(isFile);
}

export function tsrsPlatformPackage(
  platform: string = process.platform,
  libc: Libc = libcOfProcess(),
): string {
  return tsrsPackages(platform, process.arch, libc)[0];
}

function overrideOf(environment: Environment): string | undefined {
  const override = environment[TSRS_OVERRIDE];
  return override === undefined || override === '' ? undefined : override;
}

export function tsrsResolution(searchFrom: string, environment: Environment): TsrsResolution {
  const override = overrideOf(environment);
  if (override !== undefined) {
    return resolveTsrs([TSRS_OVERRIDE], () => (isFile(override) ? override : undefined), 'tsrs');
  }
  const manifest = installedIn(searchFrom, TSRS_PACKAGE, PACKAGE_MANIFEST);
  if (manifest === undefined) {
    return { file: undefined, failure: undefined };
  }
  const packageRoot = path.dirname(realpathSync(manifest));
  return resolveTsrs(
    tsrsPackages(process.platform, process.arch, libcOfProcess()),
    locatedTsrs(packageRoot, environment),
  );
}

export function locatedTsrs(
  packageRoot: string,
  environment: Environment,
  fetch: typeof fetchedBuild = fetchedBuild,
): (name: string) => string | undefined {
  return (name) =>
    installedIn(packageRoot, name, TSRS_EXECUTABLE) ??
    (name.endsWith('-musl')
      ? fetch({ name, version: TSRS_VERSION, executable: TSRS_EXECUTABLE }, environment)
      : undefined);
}

function tsrsCompilerPath(searchFrom: string, environment: Environment): string | undefined {
  return tsrsResolution(searchFrom, environment).file;
}

export function tsrsBuild(environment: Environment, searchFrom: string = PACKAGE_ROOT): string {
  const override = overrideOf(environment);
  if (override !== undefined) {
    const stats = statSync(override, { throwIfNoEntry: false });
    return `${TSRS_OVERRIDE}=${override}@${String(stats?.size ?? 0)}:${String(stats?.mtimeMs ?? 0)}`;
  }
  const manifest = installedIn(searchFrom, TSRS_PACKAGE, PACKAGE_MANIFEST);
  const parsed: unknown =
    manifest === undefined ? undefined : JSON.parse(readFileSync(manifest, 'utf8'));
  return `tsrs@${manifest === undefined ? 'missing' : textOf(fieldOf(parsed, 'version'))}`;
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

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import { parsedTsconfig } from '../../modules/tsconfig-files.mts';

const VITEST_GLOBALS = 'vitest/globals';

const VITEST_CONFIG = /^(?:vitest|vite)\.(?:config|workspace)(?:\.[\w-]+)?\.[cm]?[jt]s$/u;

const GLOBALS_ON = /\bglobals\s*:\s*true\b/u;

function configsIn(directory: string): string[] {
  return readdirSync(directory)
    .filter((name) => VITEST_CONFIG.test(name))
    .map((name) => path.join(directory, name));
}

function usesVitestGlobals(projectDirectory: string): boolean {
  const directories = ancestorDirectories(path.resolve(projectDirectory));
  const repository = directories.findIndex((directory) => existsSync(path.join(directory, '.git')));
  const searched =
    repository === -1 ? directories.slice(0, 1) : directories.slice(0, repository + 1);
  return searched.flatMap(configsIn).some((file) => GLOBALS_ON.test(readFileSync(file, 'utf8')));
}

export type PackageFinder = (specifier: string, base: string) => string | undefined;

function installedVitestGlobals(projectDirectory: string, find: PackageFinder): string | undefined {
  const from = pathToFileURL(path.join(projectDirectory, 'package.json')).href;
  try {
    const manifest = find('vitest', from);
    const file =
      manifest === undefined ? undefined : path.join(path.dirname(manifest), 'globals.d.ts');
    return file !== undefined && existsSync(file) ? file : undefined;
  } catch (error) {
    if (error instanceof Error && 'code' in error) {
      return undefined;
    }
    throw error;
  }
}

export function runnerTypeFiles(
  runner: string,
  { projectDirectory, extended }: { readonly projectDirectory: string; readonly extended: string },
  find: PackageFinder = findPackageJSON,
): string[] {
  if (runner !== 'vitest' || !usesVitestGlobals(projectDirectory)) {
    return [];
  }
  const { options } = parsedTsconfig(path.resolve(projectDirectory, extended));
  if (options.types?.includes(VITEST_GLOBALS) === true) {
    return [];
  }
  const file = installedVitestGlobals(projectDirectory, find);
  return file === undefined
    ? []
    : [path.relative(projectDirectory, file).split(path.sep).join('/')];
}

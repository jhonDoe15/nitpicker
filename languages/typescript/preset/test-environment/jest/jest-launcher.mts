import { findPackageJSON } from '../../../../../core/tooling/package-lookup/package-json.mts';
import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../../shared/messages/troubleshooting.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { withoutOptions } from '../../test-runner/script-command.mts';
import { JEST_OPTIONS_NITPICKER_SETS } from '../../test-runner/runners.mts';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';

type LauncherEntry = { readonly packageName: string; readonly bin: string };

type JestTool = {
  readonly tool: { readonly relativeToolPath?: string; readonly absoluteToolPath?: string };
  readonly leading: string[];
  readonly trailing: string[];
};

const LAUNCHERS: ReadonlyMap<string, LauncherEntry> = new Map([
  ['react-scripts', { packageName: 'react-scripts', bin: 'bin/react-scripts.js' }],
  ['craco', { packageName: '@craco/craco', bin: 'dist/bin/craco.js' }],
  ['react-app-rewired', { packageName: 'react-app-rewired', bin: 'bin/index.js' }],
  ['rescripts', { packageName: '@rescripts/cli', bin: 'bin/rescripts.js' }],
]);

type Launcher = LauncherEntry & { readonly name: string; readonly projectRoot: string };

function missingLauncher({ name, packageName, projectRoot }: Launcher, cause?: unknown): Error {
  return troubleshootingError(
    `The test script runs "${name} test", but ${packageName} is not installed in ${projectRoot}. ` +
      'Install the project dependencies, or set "tools.tests.runner" in nitpicker.config.json.',
    TROUBLESHOOTING_ANCHORS.testRunnerNotInstalled,
    { cause },
  );
}

type PackageFinder = typeof findPackageJSON;

function launcherPackageFile(launcher: Launcher, find: PackageFinder): string | undefined {
  try {
    return find(
      launcher.packageName,
      pathToFileURL(path.join(launcher.projectRoot, 'package.json')).href,
    );
  } catch (error) {
    if (fieldOf(error, 'code') === 'ERR_MODULE_NOT_FOUND') {
      throw missingLauncher(launcher, error);
    }
    throw error;
  }
}

function launcherBinary(name: string, projectRoot: string, find: PackageFinder): string {
  const entry = LAUNCHERS.get(name);
  if (entry === undefined) {
    throw new Error(`Unknown Jest launcher: ${name}`);
  }
  const launcher = { ...entry, name, projectRoot };
  const packageFile = launcherPackageFile(launcher, find);
  if (packageFile === undefined) {
    throw missingLauncher(launcher);
  }
  const binPath = containedPath(realpathSync(path.dirname(packageFile)), entry.bin);
  if (!existsSync(binPath)) {
    throw missingLauncher(launcher);
  }
  return binPath;
}

export function jestTool(
  options: { readonly liveProjectRoot: string },
  launcher?: string,
  find: PackageFinder = findPackageJSON,
): JestTool {
  if (launcher === undefined) {
    return { tool: { relativeToolPath: 'jest/bin/jest.js' }, leading: [], trailing: [] };
  }
  return {
    tool: { absoluteToolPath: launcherBinary(launcher, options.liveProjectRoot, find) },
    leading: ['test'],
    trailing: ['--watchAll=false'],
  };
}

export function jestScriptArguments(command: { readonly arguments_: readonly string[] }): string[] {
  return withoutOptions(command.arguments_, JEST_OPTIONS_NITPICKER_SETS);
}

export function jestArguments(
  command: { readonly arguments_: readonly string[] },
  nitpickerArguments: readonly string[],
  { leading, trailing }: Pick<JestTool, 'leading' | 'trailing'>,
): string[] {
  return [...leading, ...jestScriptArguments(command), ...nitpickerArguments, ...trailing];
}

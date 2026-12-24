import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import {
  firstFileIn as untypedFirstFileIn,
  isDirectory as untypedIsDirectory,
  isFile as untypedIsFile,
} from '../../../../../shared/filesystem.mts';
import { manifestScripts, testScriptCommands } from '../../test-runner/detection/test-scripts.mts';
import {
  optionEntries as untypedOptionEntries,
  rootDirIn as untypedRootDirIn,
  scriptPreloads as untypedScriptPreloads,
  scriptPreloadsBesideTests as untypedScriptPreloadsBesideTests,
  withoutComments as untypedWithoutComments,
} from './setup-option-text.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';

const firstFileIn: (root: string, names: readonly string[]) => string | undefined =
  untypedFirstFileIn;
const isDirectory: (directory: string) => boolean = untypedIsDirectory;
const isFile: (file: string) => boolean = untypedIsFile;
const optionEntries: (text: string, keys: readonly string[]) => string[] = untypedOptionEntries;
const rootDirIn: (text: string) => string | undefined = untypedRootDirIn;
const scriptPreloads: (command: string) => string[] = untypedScriptPreloads;
const scriptPreloadsBesideTests: (command: string) => string[] = untypedScriptPreloadsBesideTests;
const withoutComments: (text: string, file: string) => string = untypedWithoutComments;

const VITEST = 'vitest';
const SETUP_FILES = 'setupFiles';

const CODE_EXTENSIONS = ['ts', 'mts', 'cts', 'js', 'mjs', 'cjs'];

export const VITEST_CONFIG_NAMES = [VITEST, 'vite'].flatMap((name) =>
  CODE_EXTENSIONS.map((extension) => `${name}.config.${extension}`),
);
const JEST_CONFIG_NAMES = [...CODE_EXTENSIONS, 'json'].map(
  (extension) => `jest.config.${extension}`,
);
const MOCHA_CONFIG_NAMES = ['js', 'cjs', 'mjs', 'json', 'jsonc', 'yaml', 'yml'].map(
  (extension) => `.mocharc.${extension}`,
);
type SetupOptions = {
  readonly keys: Readonly<Record<string, readonly string[]>>;
  readonly preloads: (command: string) => string[];
};

const BESIDE_TESTS: SetupOptions = {
  keys: {
    vitest: [SETUP_FILES],
    jest: [SETUP_FILES, 'setupFilesAfterEnv'],
    mocha: ['require', 'file'],
  },
  preloads: scriptPreloadsBesideTests,
};
const ALL_SETUP: SetupOptions = {
  keys: {
    ...BESIDE_TESTS.keys,
    vitest: [SETUP_FILES, 'globalSetup'],
    jest: [SETUP_FILES, 'setupFilesAfterEnv', 'globalSetup', 'globalTeardown'],
  },
  preloads: scriptPreloads,
};
const CONFIG_NAMES: Readonly<Record<string, readonly string[]>> = {
  vitest: VITEST_CONFIG_NAMES,
  jest: JEST_CONFIG_NAMES,
  mocha: MOCHA_CONFIG_NAMES,
};
const MANIFEST_KEYS: Readonly<Record<string, string>> = { jest: 'jest', mocha: 'mocha' };
const CODE_FILE = /\.[cm]?[jt]sx?$/u;
const ROOT_DIR = /^<rootDir>\//u;
const PROJECT_GLOB = /\/\*$/u;
const PROJECT_RUNNERS = new Set(['jest', VITEST]);

function directoryNames(directory: string): string[] {
  if (!isDirectory(directory)) {
    return [];
  }
  return readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name);
}

function manifest(projectRoot: string): unknown {
  try {
    return parseJson(readFileSync(path.join(projectRoot, 'package.json'), 'utf8'));
  } catch (error) {
    if (fieldOf(error, 'code') === 'ENOENT' || error instanceof SyntaxError) {
      return {};
    }
    throw error;
  }
}

function configTexts(projectRoot: string, runner: string): string[] {
  const configPath = firstFileIn(projectRoot, CONFIG_NAMES[runner] ?? []);
  const fromConfig =
    configPath === undefined ? [] : [withoutComments(readFileSync(configPath, 'utf8'), configPath)];
  const manifestKey = MANIFEST_KEYS[runner];
  const manifestOptions: unknown =
    manifestKey === undefined ? undefined : fieldOf(manifest(projectRoot), manifestKey);
  return manifestOptions === undefined
    ? fromConfig
    : [...fromConfig, JSON.stringify(manifestOptions)];
}

function fromRootDir(entry: string, rootDir: string | undefined): string {
  return rootDir === undefined
    ? entry.replace(ROOT_DIR, '')
    : entry.replace(ROOT_DIR, () => `${rootDir}/`);
}

function configEntries(projectRoot: string, runner: string, { keys }: SetupOptions): string[] {
  const setupKeys = keys[runner] ?? [];
  return configTexts(projectRoot, runner).flatMap((text) =>
    optionEntries(text, setupKeys).map((entry) => fromRootDir(entry, rootDirIn(text))),
  );
}

function scriptEntries(projectRoot: string, { preloads }: SetupOptions): string[] {
  return testScriptCommands(manifestScripts(manifest(projectRoot))).flatMap(preloads);
}

function projectDirectories(projectRoot: string, entry: string): string[] {
  const pattern = entry.replace(ROOT_DIR, '');
  const parent = PROJECT_GLOB.test(pattern) ? pattern.replace(PROJECT_GLOB, '') : undefined;
  const candidates =
    parent === undefined
      ? [pattern]
      : directoryNames(path.join(projectRoot, parent)).map((name) => `${parent}/${name}`);
  return candidates.filter((candidate) => isDirectory(path.join(projectRoot, candidate)));
}

function projectDirectoriesOf(projectRoot: string, runner: string): string[] {
  return configTexts(projectRoot, runner)
    .flatMap((text) => optionEntries(text, ['projects']))
    .flatMap((entry) => projectDirectories(projectRoot, entry));
}

function ownEntries(projectRoot: string, runner: string, options: SetupOptions): string[] {
  if (runner === 'node') {
    return scriptEntries(projectRoot, options);
  }
  const entries = configEntries(projectRoot, runner, options);
  return runner === 'mocha' ? [...entries, ...scriptEntries(projectRoot, options)] : entries;
}

function runnerEntries(projectRoot: string, runner: string, options: SetupOptions): string[] {
  const pending = new Set(['.']);
  const entries: string[] = [];
  for (const directory of pending) {
    const root = path.join(projectRoot, directory);
    appendAll(
      entries,
      ownEntries(root, runner, options).map((file) => path.posix.join(directory, file)),
    );
    const projects = PROJECT_RUNNERS.has(runner) ? projectDirectoriesOf(root, runner) : [];
    for (const project of projects) {
      pending.add(path.posix.join(directory, project));
    }
  }
  return entries;
}

function codeFileOf(projectRoot: string, entry: string): string | undefined {
  if (CODE_FILE.test(entry)) {
    return entry;
  }
  const candidates = CODE_EXTENSIONS.flatMap((extension) => [
    `${entry}.${extension}`,
    `${entry}/index.${extension}`,
  ]);
  return candidates.find((candidate) => isFile(path.join(projectRoot, candidate)));
}

function codeFilesIn(projectRoot: string, runner: string, options: SetupOptions): string[] {
  const files = runnerEntries(projectRoot, runner, options)
    .filter((entry) => !entry.startsWith('@'))
    .map((entry) => path.posix.normalize(entry.replaceAll('\\', '/')))
    .map((entry) => codeFileOf(projectRoot, entry))
    .filter((entry) => entry !== undefined);
  return [...new Set(files)];
}

export function setupFilesIn(projectRoot: string, runner: string = VITEST): string[] {
  return codeFilesIn(projectRoot, runner, ALL_SETUP);
}

export function setupFilesBesideTestsIn(projectRoot: string, runner: string = VITEST): string[] {
  return codeFilesIn(projectRoot, runner, BESIDE_TESTS);
}

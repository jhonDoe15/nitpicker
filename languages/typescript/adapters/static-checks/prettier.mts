import { readFileSync, existsSync, symlinkSync, unlinkSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import type * as Prettier from 'prettier';
import type { StaticCheckOptions } from './arguments.mts';
import { type Finding, runNodeTool, projectFile, policyFile } from './shared.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { describeProcessEnd } from '../../../../shared/processes/process-failure.mts';
import { toolBinaryPath } from '../typed/tooling.mts';
import { prettierPrecedence, usesLayeredPrettier, readLayout } from '../../preset/head-policy.mts';
import { resolveTool } from '../../../../core/tooling/tool-resolution.mts';
import { trackTemporaryPath } from '../../../../core/tooling/temporary-files.mts';
import {
  importPrettier as importPrettierApi,
  isIgnoredByLayers,
  layeredPrettierOptions,
  prettierOptionsOf,
} from '../typed/checks/prettier-layers.mts';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { pathToFileURL } from 'node:url';
import { listUnformattedInParallel } from '../prettier/parallel-cli.mts';
import { matchingFiles } from '../prettier/matching-files.mts';
import { unsettledFiles } from '../prettier/prefilter/unsettled-files.mts';
import { formattedOrUnparsed, unparsedFilesOf } from '../prettier/unparsed/unparsed-files.mts';
import { checkedFindings, configNotLoaded } from '../prettier/formatting-findings.mts';

const PRETTIER_ERROR_STATUS = 2;
const FEW_FILES = 200;

type PrettierRequest = StaticCheckOptions & { readonly environment: Environment };

type InstalledPolicy = {
  readonly configPath: string;
  readonly ignorePath: string;
  remove(): void;
};

type PolicyLinks = {
  readonly policyConfig: string;
  readonly policyIgnore: string;
  readonly configPath: string;
  readonly ignorePath: string;
};

export async function runPrettier(
  options: PrettierRequest,
  runTool: typeof runNodeTool = runNodeTool,
): Promise<Finding[]> {
  if (options.patterns.length === 0) {
    throw new Error('Prettier requires at least one --pattern');
  }
  if (options.ignoreRelativePath === undefined) {
    throw new Error('Prettier requires --ignore-path');
  }
  const files = await matchingFiles(options.projectRoot, options.patterns);
  if (files.length === 0) {
    return [];
  }
  const installedPolicy = installPrettierPolicy(options, options.ignoreRelativePath);
  try {
    if (usesLayeredPrettier()) {
      return await layeredFormattingFindings(options, installedPolicy, files);
    }
    const unformattedFiles = unformattedFilesIn(files, { options, installedPolicy, runTool });
    return await formattingFindingsOf(options, unformattedFiles, installedPolicy.configPath);
  } finally {
    installedPolicy.remove();
  }
}

function unformattedFilesIn(
  files: readonly string[],
  {
    options,
    installedPolicy,
    runTool,
  }: {
    readonly options: PrettierRequest;
    readonly installedPolicy: InstalledPolicy;
    readonly runTool: typeof runNodeTool;
  },
): string[] {
  const patterns = unsettledPatterns(options, installedPolicy, files);
  return patterns.length === 0
    ? []
    : listUnformattedFiles({ ...options, patterns }, installedPolicy, {
        runTool,
        inOneProcess: patterns !== options.patterns && patterns.length <= FEW_FILES,
      });
}

function unsettledPatterns(
  options: PrettierRequest,
  { configPath }: InstalledPolicy,
  files: readonly string[],
): StaticCheckOptions['patterns'] {
  const { isExcluded } = readLayout();
  const kept = files.filter((file) => !isExcluded(file));
  return unsettledFiles({ ...options, configPath, files: kept }) ?? options.patterns;
}

function listUnformattedFiles(
  options: StaticCheckOptions,
  installedPolicy: InstalledPolicy,
  {
    runTool,
    inOneProcess,
  }: { readonly runTool: typeof runNodeTool; readonly inOneProcess: boolean },
): string[] {
  const exclusions = readLayout().exclude;
  return (
    listUnformattedInParallel({
      toolPath: toolBinaryPath('prettier', {
        projectRoot: options.liveProjectRoot,
        bin: 'bin/prettier.cjs',
      }),
      projectRoot: options.projectRoot,
      configPath: installedPolicy.configPath,
      ignorePath: installedPolicy.ignorePath,
      patterns: options.patterns,
      exclusions,
      inOneProcess,
    }) ?? listUnformattedFilesSerially({ options, installedPolicy, exclusions, runTool })
  );
}

function listUnformattedFilesSerially({
  options,
  installedPolicy,
  exclusions,
  runTool,
}: {
  readonly options: StaticCheckOptions;
  readonly installedPolicy: InstalledPolicy;
  readonly exclusions: readonly string[];
  readonly runTool: typeof runNodeTool;
}): string[] {
  const result = runTool({
    options,
    relativeToolPath: 'prettier/bin/prettier.cjs',
    toolArguments: [
      '--config',
      installedPolicy.configPath,
      '--ignore-path',
      installedPolicy.ignorePath,
      '--no-editorconfig',
      '--list-different',
      '--no-error-on-unmatched-pattern',
      ...options.patterns,
      ...exclusions.map((glob) => `!${glob}`),
    ],
    acceptedStatuses: [0, 1, PRETTIER_ERROR_STATUS],
  });
  const unparsedFiles =
    result.status === PRETTIER_ERROR_STATUS ? unparsedFilesOf(result.stderr) : [];
  if (unparsedFiles === undefined) {
    throw new Error(describeProcessEnd(options.kind, result));
  }
  const unformattedFiles = result.stdout
    .split(/\r?\n/)
    .map((value) => value.trim())
    .filter((value) => value.length > 0);
  if (result.status === 1 && unformattedFiles.length === 0) {
    throw new Error(`Prettier reported formatting differences without file paths`);
  }
  return [...unformattedFiles, ...unparsedFiles];
}

async function layeredFormattingFindings(
  options: StaticCheckOptions,
  installedPolicy: InstalledPolicy,
  files: readonly string[],
): Promise<Finding[]> {
  const prettier = await importPrettier();
  const policyOptions = readPrettierPolicy(installedPolicy.configPath);
  const layout = readLayout();
  const candidates = files.filter((relativePath) => !layout.isExcluded(relativePath));
  const layers = {
    precedence: prettierPrecedence(),
    policyIgnorePath: installedPolicy.ignorePath,
    projectRoot: options.projectRoot,
    liveProjectRoot: options.liveProjectRoot,
  };
  const configErrors: unknown[] = [];
  function onConfigError(error: unknown): void {
    configErrors.push(error);
  }
  const perFile = await Promise.all(
    candidates.map(async (relativePath) => {
      if (await isIgnoredByLayers(prettier, { ...layers, relativePath, onConfigError })) {
        return [];
      }
      const filepath = insideFolder(options.projectRoot, relativePath, 'Prettier source');
      const source = await readFile(filepath, 'utf8');
      const layered = await layeredPrettierOptions(prettier, {
        ...layers,
        policyOptions,
        relativePath,
        onConfigError,
      });
      const result = await formattedOrUnparsed(() =>
        prettier.format(source, { ...layered, filepath }),
      );
      return checkedFindings({ tool: options.analyzerName, relativePath, source }, result);
    }),
  );
  return [...configNotLoaded(options.analyzerName, configErrors), ...perFile.flat()];
}

async function importPrettier(): Promise<typeof Prettier> {
  return importPrettierApi(
    pathToFileURL(path.join(resolveTool('prettier').root, 'index.mjs')).href,
  );
}

function readPrettierPolicy(configPath: string): Prettier.Options {
  try {
    return prettierOptionsOf(JSON.parse(readFileSync(configPath, 'utf8')));
  } catch (error) {
    throw new Error('Prettier policy is not valid JSON', { cause: error });
  }
}

async function formattingFindingsOf(
  options: StaticCheckOptions,
  unformattedFiles: readonly string[],
  configPath: string,
): Promise<Finding[]> {
  const prettier = await importPrettier();
  const prettierOptions = readPrettierPolicy(configPath);
  const perFile = await Promise.all(
    unformattedFiles.map(async (filePath) => {
      const relativePath = projectFile(options.projectRoot, filePath);
      const absolutePath = insideFolder(options.projectRoot, relativePath, 'Prettier source');
      const source = await readFile(absolutePath, 'utf8');
      const result = await formattedOrUnparsed(() =>
        prettier.format(source, { ...prettierOptions, filepath: absolutePath }),
      );
      return checkedFindings({ tool: options.analyzerName, relativePath, source }, result);
    }),
  );
  return perFile.flat();
}

function installPrettierPolicy(
  options: StaticCheckOptions,
  ignoreRelativePath: string,
): InstalledPolicy {
  const policyConfig = policyFile(options, options.configRelativePath);
  const policyIgnore = policyFile(options, ignoreRelativePath);
  if (options.projectRoot === options.policyRoot) {
    return { configPath: policyConfig, ignorePath: policyIgnore, remove() {} };
  }
  const configPath = path.join(options.projectRoot, '.nitpicker-diff-prettier.json');
  const ignorePath = path.join(options.projectRoot, '.nitpicker-diff-prettierignore');
  if (existsSync(configPath) || existsSync(ignorePath)) {
    throw new Error('Temporary Prettier policy path already exists');
  }
  trackTemporaryPath(configPath);
  trackTemporaryPath(ignorePath);
  linkPrettierPolicy({ policyConfig, policyIgnore, configPath, ignorePath });
  return {
    configPath,
    ignorePath,
    remove() {
      unlinkSync(ignorePath);
      unlinkSync(configPath);
    },
  };
}

function linkPrettierPolicy({
  policyConfig,
  policyIgnore,
  configPath,
  ignorePath,
}: PolicyLinks): void {
  symlinkSync(policyConfig, configPath, 'file');
  try {
    symlinkSync(policyIgnore, ignorePath, 'file');
  } catch (error) {
    unlinkSync(configPath);
    throw error;
  }
}

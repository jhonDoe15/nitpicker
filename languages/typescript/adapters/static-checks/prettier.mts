import { readFileSync, existsSync, symlinkSync, unlinkSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { prettierPrecedence, usesLayeredPrettier, readLayout } from '../typed/head-policy.mts';
import type * as Prettier from 'prettier';
import type { StaticCheckOptions } from './arguments.mts';
import { type Finding, runNodeTool, projectFile, policyFile, hash } from './shared.mts';
import { describeProcessEnd } from '../../../../shared/processes/process-failure.mts';
import { resolveTool, toolBinaryPath, trackTemporaryPath } from '../typed/tooling.mts';
import {
  importPrettier as importPrettierApi,
  isIgnoredByLayers,
  layeredPrettierOptions,
  prettierOptionsOf,
} from '../typed/prettier-layers.mts';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { messageOf } from '../../../../shared/values/readers.mts';
import { formattingHunks } from '../prettier/format-hunks.mts';
import { listUnformattedInParallel } from '../prettier/parallel-cli.mts';
import { matchingFiles } from '../prettier/matching-files.mts';
import {
  type Formatted,
  formattedOrUnparsed,
  unparsedFileFinding,
  unparsedFilesOf,
} from '../prettier/unparsed/unparsed-files.mts';
import { formatAdvice } from '../../../../shared/messages/format/format-advice.mts';

const PRETTIER_ERROR_STATUS = 2;
const PRETTIER_MESSAGE = `These lines are not formatted with Prettier. ${formatAdvice()}`;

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

type FormattedSource = {
  readonly tool: string;
  readonly relativePath: string;
  readonly source: string;
};

export async function runPrettier(options: StaticCheckOptions): Promise<Finding[]> {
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
    const unformattedFiles = listUnformattedFiles(options, installedPolicy);
    return await formattingFindingsOf(options, unformattedFiles, installedPolicy.configPath);
  } finally {
    installedPolicy.remove();
  }
}

function listUnformattedFiles(
  options: StaticCheckOptions,
  installedPolicy: InstalledPolicy,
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
    }) ?? listUnformattedFilesSerially(options, installedPolicy, exclusions)
  );
}

function listUnformattedFilesSerially(
  options: StaticCheckOptions,
  installedPolicy: InstalledPolicy,
  exclusions: readonly string[],
): string[] {
  const result = runNodeTool({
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
      const source = await readFile(path.join(options.projectRoot, relativePath), 'utf8');
      const layered = await layeredPrettierOptions(prettier, {
        ...layers,
        policyOptions,
        relativePath,
        onConfigError,
      });
      const filepath = path.join(options.projectRoot, relativePath);
      const result = await formattedOrUnparsed(() =>
        prettier.format(source, { ...layered, filepath }),
      );
      return checkedFindings({ tool: options.analyzerName, relativePath, source }, result);
    }),
  );
  return [...configNotLoaded(options.analyzerName, configErrors), ...perFile.flat()];
}

function configNotLoaded(tool: string, errors: readonly unknown[]): Finding[] {
  const [first] = errors;
  if (first === undefined) {
    return [];
  }
  const reason = messageOf(first).split('\n')[0] ?? '';
  return [
    {
      tool,
      rule: 'prettier/config-not-loaded',
      path: '.',
      identity: 'config-not-loaded',
      message:
        `Prettier could not load the project's own config (${reason}), so the files it covers ` +
        "were checked without it. Install the package the config names where the project's " +
        'package.json can resolve it, or point the config at a file.',
      classification: 'descriptive',
    },
  ];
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
      const absolutePath = path.join(options.projectRoot, relativePath);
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

function checkedFindings(checked: FormattedSource, result: Formatted): Finding[] {
  if (result.formatted === undefined) {
    return [unparsedFileFinding(checked.tool, checked.relativePath, result.reason)];
  }
  return result.formatted === checked.source ? [] : formattingFindings(checked, result.formatted);
}

function formattingFindings(
  { tool, relativePath, source }: FormattedSource,
  formatted: string,
): Finding[] {
  const seen = new Map<string, number>();
  return formattingHunks(source, formatted).map((hunk) => {
    const digest = hash(`${hunk.original}\0${hunk.formatted}`);
    const occurrence = seen.get(digest) ?? 0;
    seen.set(digest, occurrence + 1);
    return {
      tool,
      rule: 'prettier/prettier',
      path: relativePath,
      identity: `format-diff:${digest}${occurrence === 0 ? '' : `#${String(occurrence)}`}`,
      message: PRETTIER_MESSAGE,
      classification: 'enforceable',
      location: { line: hunk.line, endLine: hunk.line + Math.max(hunk.count, 1) - 1 },
    };
  });
}

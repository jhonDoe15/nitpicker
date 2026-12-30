import { readFileSync } from 'node:fs';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { addToGroup, appendAll } from '../../../../../shared/lists/lists.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import { isFormattedJson, isJsonFile } from './json/formatted-json.mts';
import { fullOptions, hasPlainJsonLayout, printWidthOf } from './prettier-options.mts';
import { settledScripts } from './settled-scripts.mts';

type PrefilterRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly configPath: string;
  readonly environment: Environment;
  readonly files: readonly string[];
};

const SCRIPT = /\.[cm]?[jt]sx?$/u;
const OPTION_LIKE = /^[!-]/u;

function sourceOf(projectRoot: string, file: string): string {
  return readFileSync(insideFolder(projectRoot, file, 'Prettier source'), 'utf8');
}

function isBundledPrettier(liveProjectRoot: string): boolean {
  return (
    resolveTool('prettier', { projectRoot: liveProjectRoot }).root === resolveTool('prettier').root
  );
}

type OptionedFile = { readonly file: string; readonly prettierConfig: string };

type SettleRequest = {
  readonly projectRoot: string;
  readonly environment: Environment;
  readonly files: readonly OptionedFile[];
};

function isSettledJson(projectRoot: string, { file, prettierConfig }: OptionedFile): boolean {
  return (
    isJsonFile(file) &&
    hasPlainJsonLayout(prettierConfig) &&
    isFormattedJson(file, sourceOf(projectRoot, file), printWidthOf(prettierConfig))
  );
}

function settledAmong(
  { projectRoot, environment }: SettleRequest,
  prettierConfig: string,
  files: readonly OptionedFile[],
): readonly string[] | undefined {
  const options = fullOptions(prettierConfig);
  if (options === undefined) {
    return [];
  }
  const scripts = files.map(({ file }) => file).filter((file) => SCRIPT.test(file));
  const kept = settledScripts({ projectRoot, environment, files: scripts }, options);
  const data = files.filter((entry) => !SCRIPT.test(entry.file));
  return kept === undefined
    ? undefined
    : [
        ...kept,
        ...data.filter((entry) => isSettledJson(projectRoot, entry)).map(({ file }) => file),
      ];
}

/**
 * The files that Prettier surely keeps as they are, each under the options of its own config;
 * nothing without an engine.
 */
export function settledFiles(request: SettleRequest): ReadonlySet<string> | undefined {
  const groups = new Map<string, OptionedFile[]>();
  for (const entry of request.files) {
    addToGroup(groups, entry.prettierConfig, entry);
  }
  const settled: string[] = [];
  for (const [prettierConfig, sharing] of groups) {
    const found = settledAmong(request, prettierConfig, sharing);
    if (found === undefined) {
      return undefined;
    }
    appendAll(settled, found);
  }
  return new Set(settled);
}

export function unsettledFiles({
  projectRoot,
  liveProjectRoot,
  configPath,
  environment,
  files,
}: PrefilterRequest): readonly string[] | undefined {
  const prettierConfig = readFileSync(configPath, 'utf8');
  if (
    fullOptions(prettierConfig) === undefined ||
    !isBundledPrettier(liveProjectRoot) ||
    files.some((file) => OPTION_LIKE.test(file))
  ) {
    return undefined;
  }
  const optioned = files.map((file) => ({ file, prettierConfig }));
  const settled = settledFiles({ projectRoot, environment, files: optioned });
  return settled === undefined ? undefined : files.filter((file) => !settled.has(file)).toSorted();
}

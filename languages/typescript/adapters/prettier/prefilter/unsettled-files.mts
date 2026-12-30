import { readFileSync } from 'node:fs';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { addToGroup, appendAll } from '../../../../../shared/lists/lists.mts';
import { fullOptions } from './prettier-options.mts';
import { listedAsSettled } from './settled-files.mts';

type PrefilterRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly configPath: string;
  readonly environment: Environment;
  readonly files: readonly string[];
};

const JUDGED_BY_ENGINE = /\.(?:[cm]?[jt]sx?|json|ya?ml)$/u;
const OPTION_LIKE = /^[!-]/u;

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

function settledAmong(
  { projectRoot, environment }: SettleRequest,
  prettierConfig: string,
  files: readonly OptionedFile[],
): ReadonlySet<string> | undefined {
  const options = fullOptions(prettierConfig);
  if (options === undefined) {
    return new Set();
  }
  const judged = files.map(({ file }) => file).filter((file) => JUDGED_BY_ENGINE.test(file));
  return listedAsSettled({ projectRoot, environment, files: judged }, options);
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

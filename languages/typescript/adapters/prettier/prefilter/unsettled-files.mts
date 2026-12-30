import { readFileSync } from 'node:fs';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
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

export function unsettledFiles({
  projectRoot,
  liveProjectRoot,
  configPath,
  environment,
  files,
}: PrefilterRequest): readonly string[] | undefined {
  const prettierConfig = readFileSync(configPath, 'utf8');
  const options = fullOptions(prettierConfig);
  if (
    options === undefined ||
    !isBundledPrettier(liveProjectRoot) ||
    files.some((file) => OPTION_LIKE.test(file))
  ) {
    return undefined;
  }
  const width = printWidthOf(prettierConfig);
  const readsJson = hasPlainJsonLayout(prettierConfig);
  const scripts: string[] = [];
  const left: string[] = [];
  for (const file of files) {
    if (SCRIPT.test(file)) {
      scripts.push(file);
    } else if (!(
      readsJson &&
      isJsonFile(file) &&
      isFormattedJson(file, sourceOf(projectRoot, file), width)
    )) {
      left.push(file);
    }
  }
  const settled = settledScripts({ projectRoot, environment, files: scripts }, options);
  return settled === undefined
    ? undefined
    : [...left, ...scripts.filter((file) => !settled.has(file))].toSorted();
}

import { readFileSync } from 'node:fs';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fullOptions } from './prettier-options.mts';
import { settledFiles } from './settled-files.mts';

type PrefilterRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly configPath: string;
  readonly environment: Environment;
  readonly files: readonly string[];
};

const OPTION_LIKE = /^[!-]/u;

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

import { readFileSync } from 'node:fs';
import { engineOutput, isListable } from '../../../../../shared/engine/engine-files.mts';
import { addToGroup, appendAll } from '../../../../../shared/lists/lists.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fullOptions } from './prettier-options.mts';

const JUDGED_BY_ENGINE = /\.(?:[cm]?[jt]sx?|json|ya?ml)$/u;

type SettleListRequest = {
  readonly projectRoot: string;
  readonly environment: Environment;
  readonly files: readonly string[];
};

function listedAsSettled(
  { projectRoot, environment, files }: SettleListRequest,
  options: string,
): ReadonlySet<string> | undefined {
  if (files.length === 0) {
    return new Set();
  }
  const listed = files
    .map((file) => ({
      path: insideFolder(projectRoot, file, 'Prettier source'),
      display: file,
    }))
    .filter(isListable);
  const request = { files: listed, environment, flags: ['--options', options] };
  return engineOutput(
    'settled-files',
    request,
    (out) => new Set(readFileSync(out, 'utf8').split(/\r?\n/u).filter(Boolean)),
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

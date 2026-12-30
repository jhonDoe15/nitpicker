import { readFileSync } from 'node:fs';
import { engineOutput, isListable } from '../../../../../shared/engine/engine-files.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';

type SettleListRequest = {
  readonly projectRoot: string;
  readonly environment: Environment;
  readonly files: readonly string[];
};

/** The scripts and JSON files that Prettier would leave as they are, as far as the engine can tell; nothing without an engine. */
export function listedAsSettled(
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

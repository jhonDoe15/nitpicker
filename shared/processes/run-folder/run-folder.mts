import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import type { Environment } from '../environment.mts';

export const SHARED_BUILD_DIRECTORY_ENVIRONMENT = 'NITPICKER_SHARED_BUILD_DIRECTORY';

/**
 * Where an analyzer makes its temporary folders: inside the run's shared folder, which the process that
 * started the analyzer removes even when it had to kill it, or in the system's folder outside a run.
 */
export function runTemporaryFolder(environment: Environment = process.env): string {
  const shared = environment[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  return shared === undefined || shared === '' || !existsSync(shared) ? tmpdir() : shared;
}

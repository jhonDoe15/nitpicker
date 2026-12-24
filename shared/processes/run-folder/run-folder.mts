import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import type { Environment } from '../environment.mts';

export const SHARED_BUILD_DIRECTORY_ENVIRONMENT = 'NITPICKER_SHARED_BUILD_DIRECTORY';

export function runTemporaryFolder(environment: Environment = process.env): string {
  const shared = environment[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  return shared === undefined || shared === '' || !existsSync(shared) ? tmpdir() : shared;
}

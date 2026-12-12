import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { STORED_LISTINGS_VARIABLE } from '../../../shared/project-files/stored/stored-listings.mts';
import { trackTemporaryPath } from '../temporary-files.mts';

const trackPath: (filePath: string) => string = trackTemporaryPath;

type Environments = {
  readonly environment: NodeJS.ProcessEnv;
  readonly spawnEnvironment: NodeJS.ProcessEnv;
};

function sharedFolder(inherited: string | undefined): string {
  return inherited === undefined || inherited === ''
    ? trackPath(mkdtempSync(path.join(tmpdir(), 'nitpicker-listings-')))
    : inherited;
}

export function withRunListings<Run extends Environments>(
  run: Run,
  host: NodeJS.ProcessEnv = process.env,
): Run {
  const inherited = [run.environment[STORED_LISTINGS_VARIABLE], host[STORED_LISTINGS_VARIABLE]];
  const shared = { [STORED_LISTINGS_VARIABLE]: sharedFolder(inherited.find(Boolean)) };
  Object.assign(host, shared);
  return {
    ...run,
    environment: run.environment === host ? host : { ...run.environment, ...shared },
    spawnEnvironment: { ...run.spawnEnvironment, ...shared },
  };
}

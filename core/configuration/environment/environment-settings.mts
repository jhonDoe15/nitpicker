import { existsSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { resolveMaxParallel } from '../../../shared/processes/machine-capacity.mts';
import type { Environment } from '../../../shared/processes/environment.mts';

const ENGINE_VARIABLE = 'NITPICKER_ENGINE';
const ENGINE_OFF = 'off';

function isFile(file: string): boolean {
  return existsSync(file) && statSync(file).isFile();
}

function assertEngineOverride(environment: Environment): void {
  const chosen = environment[ENGINE_VARIABLE];
  if (chosen === undefined || chosen === '' || chosen === ENGINE_OFF) {
    return;
  }
  if (!isFile(path.resolve(chosen))) {
    throw new Error(
      `${ENGINE_VARIABLE} is "${chosen}", which is not a file. Set it to the path of a nitpicker engine binary, ` +
        `to "${ENGINE_OFF}" to run without the engine, or unset it to use the packaged one.`,
    );
  }
}

function assertTemporaryFolder(folder: string): void {
  if (!(existsSync(folder) && statSync(folder).isDirectory())) {
    throw new Error(
      `The temporary folder "${folder}" is not a folder. Set TMPDIR (TEMP on Windows) to a folder that exists.`,
    );
  }
}

export function assertEnvironmentSettings(
  environment: Environment,
  temporaryFolder: string = tmpdir(),
): void {
  assertEngineOverride(environment);
  resolveMaxParallel(environment);
  assertTemporaryFolder(temporaryFolder);
}

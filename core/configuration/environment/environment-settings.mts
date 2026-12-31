import { existsSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import {
  ENGINE_BUILD,
  currentHost,
  engineCandidates,
  type EngineHost,
  findEngine,
} from '../../../shared/engine/engine-binary.mts';
import { isFile } from '../../../shared/filesystem.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../shared/messages/troubleshooting.mts';
import { resolveMaxParallel } from '../../../shared/processes/machine-capacity.mts';
import type { Environment } from '../../../shared/processes/environment.mts';

const ENGINE_VARIABLE = 'NITPICKER_ENGINE';
const ENGINE_OFF = 'off';
const ENGINE_PLATFORMS: ReadonlySet<string> = new Set([
  'linux-x64',
  'linux-arm64',
  'darwin-x64',
  'darwin-arm64',
  'win32-x64',
  'win32-arm64',
]);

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

/** Whether nitpicker ships an engine for an operating system and CPU, by Node's names for them. */
export function shipsEngine({ platform, arch }: Pick<EngineHost, 'platform' | 'arch'>): boolean {
  return ENGINE_PLATFORMS.has(`${platform}-${arch}`);
}

function missingEngineAdvice({ root, exists }: EngineHost): string {
  return exists(path.join(root, 'engine', 'Cargo.toml'))
    ? `This is a checkout of nitpicker, so build the engine in it: ${ENGINE_BUILD}`
    : 'Install nitpicker again on this machine, with every file of its package: a step that copies or prunes ' +
        'node_modules can leave the engine out';
}

/** Stops a run that has no engine to check with, unless the engine is turned off. */
export function assertEngine(environment: Environment, host: EngineHost = currentHost()): void {
  if (environment[ENGINE_VARIABLE] === ENGINE_OFF || findEngine(environment, host) !== undefined) {
    return;
  }
  const name = `${host.platform}-${host.arch}`;
  if (!shipsEngine(host)) {
    throw troubleshootingError(
      `nitpicker has no engine for ${name}, so a check cannot run here. ` +
        'It runs on Linux, macOS and Windows, each on x64 and arm64',
      TROUBLESHOOTING_ANCHORS.noEngineForPlatform,
    );
  }
  const [packaged = ''] = engineCandidates(host);
  throw troubleshootingError(
    `The nitpicker engine for ${name} is missing, so a check cannot run: there is no ${packaged}. ` +
      missingEngineAdvice(host),
    TROUBLESHOOTING_ANCHORS.engineMissing,
  );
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
  assertEngine(environment);
  resolveMaxParallel(environment);
  assertTemporaryFolder(temporaryFolder);
}

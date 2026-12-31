import { spawn } from 'node:child_process';
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { setImmediate } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { signalChildProcess } from '../../../../core/diff/execution/processes/children.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../shared/processes/run-folder/run-folder.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import {
  HEARTBEAT_FILE,
  HEARTBEAT_MS,
  REQUEST_FILE,
  RESULT_FILE,
  STAMPS_FILE,
  STATUS_FILE,
} from './reuse-files.mts';

const COMPUTE = 'compute';
const STOP_SIGNALS: readonly NodeJS.Signals[] = ['SIGINT', 'SIGTERM', 'SIGHUP'];

function writeText(file: string, text: string): void {
  const partial = `${file}.partial`;
  writeFileSync(partial, text);
  renameSync(partial, file);
}

function writeWhole(file: string, value: unknown): void {
  writeText(file, JSON.stringify(value));
}

async function requestIn(folder: string): Promise<string> {
  const file = path.join(folder, REQUEST_FILE);
  if (existsSync(file)) {
    return readFileSync(file, 'utf8');
  }
  const { plannedRunRequest } = await import('./planned/planned-request.mts');
  const planned = plannedRunRequest(folder);
  if (planned === undefined) {
    process.exit(1);
  }
  writeText(file, planned);
  return planned;
}

async function compute(folder: string): Promise<void> {
  const [notice, frozen, ahead, requests] = await Promise.all([
    import('../../../../shared/engine/notices/notice-scope.mts'),
    import('../../../../shared/project-files/scope/frozen-checks.mts'),
    import('./reuse-ahead-compute.mts'),
    import('./reuse-request.mts'),
  ]);
  const warnings = ahead.plainWarningsOf(process);
  const request = await requestIn(folder);
  const result = frozen.withFrozenListings(() => {
    const stamps = requests.sourceStamps(request);
    writeWhole(path.join(folder, STAMPS_FILE), stamps);
    const { value: part, notices } = notice.collectEngineNotices(() =>
      ahead.computeAheadPart(request),
    );
    return { stamps, part, notices };
  });
  await setImmediate();
  writeWhole(path.join(folder, RESULT_FILE), { ...result, warnings });
}

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error instanceof Error && 'code' in error && error.code === 'EPERM';
  }
}

function supervise(parent: number, folder: string): void {
  const child = spawn(
    process.execPath,
    [fileURLToPath(import.meta.url), String(parent), folder, COMPUTE],
    {
      stdio: 'ignore',
      detached: process.platform !== 'win32',
      env: { [SHARED_BUILD_DIRECTORY_ENVIRONMENT]: folder, ...runnerEnvironment() },
    },
  );
  const beat = path.join(folder, HEARTBEAT_FILE);
  function endChild(): void {
    signalChildProcess(child, 'SIGKILL');
    removeQuietly(folder);
  }
  function stopChild(): void {
    endChild();
    process.exit(1);
  }
  function heartbeat(): void {
    try {
      writeFileSync(beat, '');
    } catch (error) {
      endChild();
      throw new Error('The folder of the reuse facts run is gone', { cause: error });
    }
  }
  heartbeat();
  const watch = setInterval(() => {
    if (!isAlive(parent)) {
      stopChild();
    }
    heartbeat();
  }, HEARTBEAT_MS);
  function finish(passed: boolean): void {
    clearInterval(watch);
    writeWhole(path.join(folder, STATUS_FILE), { passed });
  }
  child.on('error', () => {
    finish(false);
  });
  child.on('exit', (code) => {
    finish(code === 0);
  });
  for (const signal of STOP_SIGNALS) {
    process.on(signal, stopChild);
  }
}

const [parent = '0', folder = '', mode] = process.argv.slice(2);
if (mode === COMPUTE) {
  await compute(folder);
} else {
  supervise(Number(parent), folder);
}

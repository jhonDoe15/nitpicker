import { spawn } from 'node:child_process';
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { collectEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { withFrozenListings } from '../../../../shared/project-files/scope/frozen-checks.mts';
import { computeAheadPart } from './reuse-ahead-compute.mts';
import {
  HEARTBEAT_FILE,
  HEARTBEAT_MS,
  REQUEST_FILE,
  RESULT_FILE,
  STAMPS_FILE,
  STATUS_FILE,
} from './reuse-files.mts';
import { sourceStamps } from './reuse-request.mts';
import { plannedRunRequest } from './planned/planned-request.mts';

const COMPUTE = 'compute';

function writeText(file: string, text: string): void {
  const partial = `${file}.partial`;
  writeFileSync(partial, text);
  renameSync(partial, file);
}

function writeWhole(file: string, value: unknown): void {
  writeText(file, JSON.stringify(value));
}

function requestIn(folder: string): string {
  const file = path.join(folder, REQUEST_FILE);
  if (existsSync(file)) {
    return readFileSync(file, 'utf8');
  }
  const planned = plannedRunRequest(folder);
  if (planned === undefined) {
    process.exit(1);
  }
  writeText(file, planned);
  return planned;
}

function compute(folder: string): void {
  const request = requestIn(folder);
  const result = withFrozenListings(() => {
    const stamps = sourceStamps(request);
    writeWhole(path.join(folder, STAMPS_FILE), stamps);
    const { value: part, notices } = collectEngineNotices(() => computeAheadPart(request));
    return { stamps, part, notices };
  });
  writeWhole(path.join(folder, RESULT_FILE), result);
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
    { stdio: 'ignore' },
  );
  const beat = path.join(folder, HEARTBEAT_FILE);
  function stopChild(): void {
    child.kill();
    process.exit(1);
  }
  function heartbeat(): void {
    try {
      writeFileSync(beat, '');
    } catch (error) {
      child.kill();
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
  process.on('SIGTERM', stopChild);
}

const [parent = '0', folder = '', mode] = process.argv.slice(2);
if (mode === COMPUTE) {
  compute(folder);
} else {
  supervise(Number(parent), folder);
}

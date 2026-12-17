import { spawn } from 'node:child_process';
import { readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { callUntyped, findingsOf } from '../../adapters/typed/java-values.mts';
import { computeReusePart, reviewPart } from './reuse-ahead.mts';
import { reviewRuleFindings } from '../project-wide.mts';
import {
  HEARTBEAT_FILE,
  HEARTBEAT_MS,
  REQUEST_FILE,
  RESULT_FILE,
  STATUS_FILE,
} from './reuse-files.mts';
import { reviewInputsOf, sourceStamps } from './reuse-request.mts';

const COMPUTE = 'compute';

function writeWhole(file: string, value: unknown): void {
  const partial = `${file}.partial`;
  writeFileSync(partial, JSON.stringify(value));
  renameSync(partial, file);
}

/** The part the request's `part` field names: the reuse facts or the source-only review rules. */
function computePart(request: string): unknown {
  const review = reviewInputsOf(request);
  if (review === undefined) {
    return computeReusePart(request);
  }
  const { projectRoot, ...inputs } = review;
  return reviewPart(findingsOf(callUntyped(reviewRuleFindings, projectRoot, inputs)));
}

function compute(folder: string): void {
  const request = readFileSync(path.join(folder, REQUEST_FILE), 'utf8');
  const stamps = sourceStamps(request);
  writeWhole(path.join(folder, RESULT_FILE), { stamps, part: computePart(request) });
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

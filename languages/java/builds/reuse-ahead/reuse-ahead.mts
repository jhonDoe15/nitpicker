import { type ChildProcess, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readReusePart, withSharedUsage } from '../../adapters/reuse/jvm-reuse-facts.mts';
import type { ReusePart } from '../../adapters/reuse/jvm-reuse-types.mts';
import {
  findingsOf,
  type JavaFinding,
  type JavaPolicy,
} from '../../adapters/typed/java-values.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  REQUEST_FILE,
  RESULT_FILE,
  STATUS_FILE,
  HEARTBEAT_FILE,
  SILENCE_LIMIT_MS,
  reusePartOf,
} from './reuse-files.mts';
import { removeQuietly } from '../cleanup/remove-quietly.mts';
import {
  partOf,
  requestOf,
  reuseRequest,
  reviewPolicy,
  reviewRequest,
  sourceStamps,
} from './reuse-request.mts';

type Launch = (folder: string) => ChildProcess;
type Started = {
  readonly folder: string;
  readonly child: ChildProcess;
  readonly since: number;
  readonly part: string;
};
type Settled = { readonly part: unknown; readonly failure?: unknown };
type ReviewOptions<Project> = {
  readonly projects: readonly Project[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};
type WideOptions = {
  readonly projects: readonly unknown[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};

const PROCESS = fileURLToPath(
  checkoutModuleUrl(new URL('reuse-ahead-process.mjs', import.meta.url)),
);
const POLL_MS = 50;
function startedRuns() {
  const runs = new Map<string, Started>();
  return {
    has: (request: string): boolean => runs.has(request),
    add(request: string, run: Started): void {
      runs.set(request, run);
    },
    take(request: string): Started | undefined {
      const run = runs.get(request);
      runs.delete(request);
      return run;
    },
    takeAll(part?: string): Started[] {
      const taken = [...runs].filter(([, run]) => part === undefined || run.part === part);
      for (const [request] of taken) {
        runs.delete(request);
      }
      return taken.map(([, run]) => run);
    },
  };
}

const started = startedRuns();

export function launchReuseProcess(folder: string): ChildProcess {
  return spawn(process.execPath, [PROCESS, String(process.pid), folder], {
    stdio: 'ignore',
  });
}

export function startReuseAhead(request: string, launch: Launch = launchReuseProcess): void {
  if (started.has(request)) {
    return;
  }
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-reuse-'));
  writeFileSync(path.join(folder, REQUEST_FILE), request);
  const child = launch(folder);
  child.on('error', () => undefined);
  child.unref();
  started.add(request, { folder, child, since: Date.now(), part: partOf(request) });
}

function stop({ folder, child }: Started): void {
  if (child.exitCode === null && child.signalCode === null) {
    child.kill();
  }
  removeQuietly(folder);
}

/** Stops the ahead runs of one part, or of every part when none is named. */
export function stopReuseAhead(part?: string): void {
  for (const run of started.takeAll(part)) {
    stop(run);
  }
}

function pause(milliseconds: number): void {
  Atomics.wait(
    new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)),
    0,
    0,
    milliseconds,
  );
}

function isRunning({ folder, since }: Started): boolean {
  const beat = path.join(folder, HEARTBEAT_FILE);
  const last = existsSync(beat) ? statSync(beat).mtimeMs : since;
  return Date.now() - last < SILENCE_LIMIT_MS;
}

function pollsWhile(isWaiting: () => boolean): Iterable<number> {
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<number, undefined> =>
        isWaiting() ? { done: false, value: POLL_MS } : { done: true, value: undefined },
    }),
  };
}

function awaitStatus(run: Started): boolean {
  const status = path.join(run.folder, STATUS_FILE);
  for (const milliseconds of pollsWhile(() => !existsSync(status) && isRunning(run))) {
    pause(milliseconds);
  }
  return existsSync(status) && fieldOf(JSON.parse(readFileSync(status, 'utf8')), 'passed') === true;
}

function readResult(folder: string, request: string): unknown {
  const result: unknown = JSON.parse(readFileSync(path.join(folder, RESULT_FILE), 'utf8'));
  const stamps = JSON.stringify(fieldOf(result, 'stamps'));
  if (stamps !== JSON.stringify(sourceStamps(request))) {
    return undefined;
  }
  return fieldOf(result, 'part');
}

/**
 * The result of the ahead run started for exactly `request`, once it passed and its sources are
 * unchanged; undefined otherwise. Runs of the same part for other inputs are stopped, since
 * nothing will take them; runs of the other parts keep going.
 */
function takeAhead(request: string): unknown {
  const run = started.take(request);
  stopReuseAhead(partOf(request));
  if (run === undefined) {
    return undefined;
  }
  try {
    return settled(run, request).part;
  } finally {
    stop(run);
  }
}

export function takeReuseAhead(request: string): ReusePart | undefined {
  return reusePartOf(takeAhead(request));
}

function settled(run: Started, request: string): Settled {
  try {
    return { part: awaitStatus(run) ? readResult(run.folder, request) : undefined };
  } catch (error) {
    return { part: undefined, failure: error };
  }
}

export function computeReusePart(request: string): ReusePart {
  const { projectRoot, ...options } = requestOf(request);
  return readReusePart(projectRoot, options);
}

function storedPart(part: ReusePart): ReusePart | undefined {
  return reusePartOf(JSON.parse(JSON.stringify(part)));
}

export function jvmReuseAhead(
  projectRoot: string,
  options: WideOptions,
): { findings: JavaFinding[]; imports: unknown } {
  const request = reuseRequest(projectRoot, options);
  const part = takeReuseAhead(request) ?? computeReusePart(request);
  return withSharedUsage(storedPart(part) ?? part, options);
}

/** What an ahead run of the review part writes as its result part. */
export function reviewPart(findings: readonly JavaFinding[]): { findings: readonly JavaFinding[] } {
  return { findings };
}

function reviewFindingsOf(part: unknown): JavaFinding[] | undefined {
  const findings = fieldOf(part, 'findings');
  return Array.isArray(findings) ? findingsOf(findings) : undefined;
}

/**
 * The source-only review rules of the project-wide report: taken from the ahead run started for
 * these exact inputs (`startGradleReuse`), or computed here by `compute` when that run is missing,
 * failed, late past its silence limit, stale or cannot carry the inputs. Both get the same
 * `reviewPolicy` subset of the policy.
 */
export function reviewRulesAhead<Project>(
  projectRoot: string,
  { projects, kotlin, policy }: ReviewOptions<Project>,
  compute: (projectRoot: string, options: ReviewOptions<Project>) => JavaFinding[],
): JavaFinding[] {
  const inputs = { projects, kotlin, policy: reviewPolicy(policy) };
  const request = reviewRequest(projectRoot, inputs);
  const ahead = request === undefined ? undefined : reviewFindingsOf(takeAhead(request));
  return ahead ?? compute(projectRoot, inputs);
}

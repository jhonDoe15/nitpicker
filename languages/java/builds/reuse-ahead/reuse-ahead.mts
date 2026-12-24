import { type ChildProcess, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { noteStoredNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { readReusePart, withSharedUsage } from '../../adapters/reuse/jvm-reuse-facts.mts';
import type { ReusePart } from '../../adapters/reuse/jvm-reuse-types.mts';
import {
  findingsOf,
  type JavaFinding,
  type JavaPolicy,
} from '../../adapters/typed/java-values.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { required } from '../../../../shared/logic/typed/term-parts.mts';
import {
  GRADLE_PLAN_FILE,
  PLANNED_FILE,
  REQUEST_FILE,
  RESULT_FILE,
  STATUS_FILE,
  HEARTBEAT_FILE,
  SILENCE_LIMIT_MS,
  pollsWhile,
  reusePartOf,
} from './reuse-files.mts';
import { pause } from '../../../../shared/engine/module/session/session-launch.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import {
  partOf,
  REVIEW_PART,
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
type Result = { readonly part: unknown; readonly notices: unknown };
type Settled = { readonly result: Result | undefined; readonly failure?: unknown };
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

function launchIn(folder: string, launch: Launch): ChildProcess {
  const child = launch(folder);
  child.on('error', () => undefined);
  child.unref();
  return child;
}

/** Starts an ahead run for a request; it replaces any other ahead run of the same part. */
export function startReuseAhead(request: string, launch: Launch = launchReuseProcess): void {
  if (started.has(request)) {
    return;
  }
  stopReuseAhead(partOf(request));
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-reuse-'));
  writeFileSync(path.join(folder, REQUEST_FILE), request);
  const child = launchIn(folder, launch);
  started.add(request, { folder, child, since: Date.now(), part: partOf(request) });
}

function stop({ folder, child }: Started): void {
  if (child.pid !== undefined && child.exitCode === null && child.signalCode === null) {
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

/** A review run started before Gradle: the key that claims it and the plan file Gradle writes. */
export type PlannedReview = { readonly key: string; readonly planFile: string };

/**
 * Starts a review run that waits for the module plan Gradle writes to `planFile` and builds its
 * request from it (`planned.json` holds the other inputs). It is used only once
 * `claimPlannedReview` finds that request equal to the one read from Gradle's report.
 */
export function startPlannedReview(
  planned: unknown,
  launch: Launch = launchReuseProcess,
): PlannedReview {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-review-'));
  writeFileSync(path.join(folder, PLANNED_FILE), JSON.stringify(planned));
  const key = `planned:${folder}`;
  started.add(key, {
    folder,
    child: launchIn(folder, launch),
    since: Date.now(),
    part: REVIEW_PART,
  });
  return { key, planFile: path.join(folder, GRADLE_PLAN_FILE) };
}

function plannedRequest(run: Started): string | undefined {
  if (!existsSync(path.join(run.folder, GRADLE_PLAN_FILE))) {
    return undefined;
  }
  const request = path.join(run.folder, REQUEST_FILE);
  const status = path.join(run.folder, STATUS_FILE);
  for (const milliseconds of pollsWhile(
    () => !existsSync(request) && !existsSync(status) && isRunning(run),
    POLL_MS,
  )) {
    pause(milliseconds);
  }
  return existsSync(request) ? readFileSync(request, 'utf8') : undefined;
}

/**
 * Keeps the planned review run as the ahead run of `request` when it computes exactly that
 * request, and stops it otherwise (no plan written, other modules or roots, too few sources).
 */
export function claimPlannedReview(key: string | undefined, request: string | undefined): void {
  const run = key === undefined ? undefined : started.take(key);
  if (run === undefined) {
    return;
  }
  if (request !== undefined && !started.has(request) && plannedRequest(run) === request) {
    started.add(request, run);
    return;
  }
  stop(run);
}

function isRunning({ folder, since }: Started): boolean {
  const beat = path.join(folder, HEARTBEAT_FILE);
  const last = existsSync(beat) ? statSync(beat).mtimeMs : since;
  return Date.now() - last < SILENCE_LIMIT_MS;
}

function awaitStatus(run: Started): boolean {
  const status = path.join(run.folder, STATUS_FILE);
  for (const milliseconds of pollsWhile(() => !existsSync(status) && isRunning(run), POLL_MS)) {
    pause(milliseconds);
  }
  return existsSync(status) && fieldOf(JSON.parse(readFileSync(status, 'utf8')), 'passed') === true;
}

function readResult(folder: string, request: string): Result | undefined {
  const result: unknown = JSON.parse(readFileSync(path.join(folder, RESULT_FILE), 'utf8'));
  const stamps = JSON.stringify(fieldOf(result, 'stamps'));
  if (stamps !== JSON.stringify(sourceStamps(request))) {
    return undefined;
  }
  return { part: fieldOf(result, 'part'), notices: fieldOf(result, 'notices') };
}

function takeAhead<Part>(
  request: string,
  decode: (value: unknown) => Part | undefined,
): Part | undefined {
  const run = started.take(request);
  stopReuseAhead(partOf(request));
  if (run === undefined) {
    return undefined;
  }
  try {
    const { result } = settled(run, request);
    const part = decode(result?.part);
    if (part !== undefined) {
      noteStoredNotices(result?.notices);
    }
    return part;
  } finally {
    stop(run);
  }
}

export function takeReuseAhead(request: string): ReusePart | undefined {
  return takeAhead(request, reusePartOf);
}

function settled(run: Started, request: string): Settled {
  try {
    return { result: awaitStatus(run) ? readResult(run.folder, request) : undefined };
  } catch (error) {
    return { result: undefined, failure: error };
  }
}

export function computeReusePart(request: string): ReusePart {
  const { projectRoot, ...options } = requestOf(request);
  return readReusePart(projectRoot, options);
}

function storedPart(part: ReusePart): ReusePart {
  return required(reusePartOf(JSON.parse(JSON.stringify(part))), 'stored reuse part');
}

export function jvmReuseAhead(
  projectRoot: string,
  options: WideOptions,
): { findings: JavaFinding[]; imports: unknown } {
  const request = reuseRequest(projectRoot, options);
  const part = takeReuseAhead(request) ?? computeReusePart(request);
  return withSharedUsage(storedPart(part), options);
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
  const ahead = request === undefined ? undefined : takeAhead(request, reviewFindingsOf);
  return ahead ?? compute(projectRoot, inputs);
}

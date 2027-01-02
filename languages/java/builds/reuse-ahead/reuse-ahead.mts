import type { SourceProject } from '../../adapters/review-rules/review-types.mts';
import { type ChildProcess, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import {
  engineEnvironment,
  withEngineEnvironment,
} from '../../../../shared/engine/engine-environment.config.mts';
import { withEngineSetting } from '../../../../shared/engine/setting/engine-setting.mts';
import { noteStoredNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { readReusePart, withSharedUsage } from '../../adapters/reuse/jvm-reuse-facts.mts';
import type { ReusePart } from '../../adapters/reuse/jvm-reuse-types.mts';
import {
  findingsOf,
  type JavaFinding,
  type JavaPolicy,
} from '../../adapters/typed/java-values.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import { required } from '../../../../shared/logic/typed/term-parts.mts';
import {
  REQUEST_FILE,
  RESULT_FILE,
  STATUS_FILE,
  WAIT_LIMIT_MS,
  isRunning,
  launchIn,
  type Launch,
  pollsWhile,
  reusePartOf,
  started,
  type Started,
  stop,
} from './reuse-files.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { pause } from '../../../../shared/engine/module/session/session-launch.mts';
import {
  partOf,
  requestOf,
  REUSE_PART,
  reuseRequest,
  REVIEW_PART,
  reviewPolicy,
  reviewRequest,
  sourceStamps,
} from './reuse-request.mts';
import { engineReusePart, engineReviewFindings, launchEngineRun } from './engine/engine-ahead.mts';

type Result = {
  readonly part: unknown;
  readonly notices: unknown;
  readonly warnings: readonly string[];
};
type Settled = { readonly result: Result | undefined; readonly failure?: unknown };
type ReviewOptions<Project extends SourceProject> = {
  readonly projects: readonly Project[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};

const PROCESS = fileURLToPath(
  checkoutModuleUrl(new URL('reuse-ahead-process.mjs', import.meta.url)),
);
const POLL_MS = 50;
export function launchReuseProcess(
  folder: string,
  environment: NodeJS.ProcessEnv = runnerEnvironment(),
): ChildProcess {
  return spawn(process.execPath, [PROCESS, String(process.pid), folder], {
    stdio: 'ignore',
    detached: process.platform !== 'win32',
    env: environment,
  });
}

/**
 * Starts an ahead run for a request; it replaces any other ahead run of the same part. The engine computes Java's
 * reuse part and source rules itself, so no Node helper starts for them.
 */
export function startReuseAhead(request: string, launch?: Launch): void {
  if (started.has(request)) {
    return;
  }
  stopReuseAhead(partOf(request));
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-reuse-'));
  writeFileSync(path.join(folder, REQUEST_FILE), request);
  started.add(request, launchedRun(folder, request, launch));
}

function launchedRun(folder: string, request: string, launch: Launch | undefined): Started {
  const part = partOf(request);
  const isEnginePart = part === REUSE_PART || part === REVIEW_PART;
  const own = launch === undefined && isEnginePart ? launchEngineRun(folder, request) : undefined;
  const run = { folder, since: Date.now(), part };
  if (own !== undefined) {
    own.unref();
    return { ...run, child: own, kind: 'engine' };
  }
  const helper = launch ?? ((inFolder: string) => launchReuseProcess(inFolder));
  return { ...run, child: launchIn(folder, helper) };
}

/** Stops the ahead runs of one part, or of every part when none is named. */
export function stopReuseAhead(part?: string): void {
  for (const run of started.takeAll(part)) {
    stop(run);
  }
}

function awaitStatus(run: Started, waitMs: number): boolean {
  const status = path.join(run.folder, STATUS_FILE);
  const deadline = Date.now() + waitMs;
  function waiting(): boolean {
    return !existsSync(status) && isRunning(run) && Date.now() < deadline;
  }
  for (const milliseconds of pollsWhile(waiting, POLL_MS)) {
    pause(milliseconds);
  }
  return existsSync(status) && fieldOf(parseJson(readFileSync(status, 'utf8')), 'passed') === true;
}

function readResult(folder: string, request: string): Result | undefined {
  const result: unknown = JSON.parse(readFileSync(path.join(folder, RESULT_FILE), 'utf8'));
  const stamps = JSON.stringify(fieldOf(result, 'stamps'));
  if (stamps !== JSON.stringify(sourceStamps(request))) {
    return undefined;
  }
  return {
    part: fieldOf(result, 'part'),
    notices: fieldOf(result, 'notices'),
    warnings: textsOf(fieldOf(result, 'warnings')),
  };
}

export function takeAhead(request: string, waitMs = WAIT_LIMIT_MS): unknown {
  const run = started.take(request);
  stopReuseAhead(partOf(request));
  if (run === undefined) {
    return undefined;
  }
  try {
    const { result } = settled(run, request, waitMs);
    noteStoredNotices(result?.notices);
    for (const warning of result?.warnings ?? []) {
      process.emitWarning(warning);
    }
    return result?.part;
  } finally {
    stop(run);
  }
}

function takeEngineRun<Value>(
  run: Started,
  request: string,
  read: (run: Started, request: string) => Value | undefined,
): Value | undefined {
  started.take(request);
  stopReuseAhead(partOf(request));
  try {
    const value = attempt(() => (awaitStatus(run, WAIT_LIMIT_MS) ? read(run, request) : undefined));
    return value.ok ? value.value : undefined;
  } finally {
    stop(run);
  }
}

export function takeReuseAhead(request: string): ReusePart | undefined {
  const run = started.get(request);
  return run?.kind === 'engine'
    ? takeEngineRun(run, request, engineReusePart)
    : reusePartOf(takeAhead(request));
}

function takeReviewAhead(request: string): JavaFinding[] | undefined {
  const run = started.get(request);
  return run?.kind === 'engine'
    ? takeEngineRun(run, request, engineReviewFindings)
    : reviewFindingsOf(takeAhead(request));
}

function settled(run: Started, request: string, waitMs: number): Settled {
  try {
    return { result: awaitStatus(run, waitMs) ? readResult(run.folder, request) : undefined };
  } catch (error) {
    return { result: undefined, failure: error };
  }
}

export function computeReusePart(request: string): ReusePart {
  const { projectRoot, ...options } = requestOf(request);
  return withEngineEnvironment(
    withEngineSetting(engineEnvironment(), options.policy.engineSetting),
    () => readReusePart(projectRoot, options),
  );
}

function storedPart(part: ReusePart): ReusePart {
  return required(reusePartOf(JSON.parse(JSON.stringify(part))), 'stored reuse part');
}

export function jvmReuseAhead(
  projectRoot: string,
  options: ReviewOptions<SourceProject>,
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
 * failed, late past its silence or wait limit, stale or cannot carry the inputs. Both get the same
 * `reviewPolicy` subset of the policy.
 */
export function reviewRulesAhead<Project extends SourceProject>(
  projectRoot: string,
  { projects, kotlin, policy }: ReviewOptions<Project>,
  compute: (projectRoot: string, options: ReviewOptions<Project>) => JavaFinding[],
): JavaFinding[] {
  const inputs = { projects, kotlin, policy: reviewPolicy(policy) };
  const request = reviewRequest(projectRoot, inputs);
  const ahead = request === undefined ? undefined : takeReviewAhead(request);
  return ahead ?? compute(projectRoot, inputs);
}

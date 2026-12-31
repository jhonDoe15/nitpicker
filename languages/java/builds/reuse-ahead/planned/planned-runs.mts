import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { launchReuseProcess } from '../reuse-ahead.mts';
import { isEngineRunOutdated, launchPlannedEngineReuse } from '../engine/engine-ahead.mts';
import type { JavaPolicy } from '../../../adapters/typed/java-values.mts';
import {
  GRADLE_PLAN_FILE,
  isRunning,
  launchIn,
  type Launch,
  PLANNED_FILE,
  pollsWhile,
  REQUEST_FILE,
  STAMPS_FILE,
  started,
  type Started,
  STATUS_FILE,
  stop,
} from '../reuse-files.mts';
import { REUSE_PART, REVIEW_PART, sourceStamps } from '../reuse-request.mts';

const POLL_MS = 50;

/** The runs started before Gradle: the key that claims them and the plan file Gradle writes. */
export type PlannedReview = { readonly key: string; readonly planFile: string };

type Planned = Readonly<Record<string, unknown>>;
type PlannedReuse = Planned & {
  readonly projectRoot: string;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};

function reuseKey(key: string): string {
  return `${REUSE_PART}:${key}`;
}

function launchPlanned(
  folder: string,
  planned: Planned & { readonly part: string; readonly planFile: string },
  launch: Launch,
): Started {
  writeFileSync(path.join(folder, PLANNED_FILE), JSON.stringify(planned));
  const { part, planFile } = planned;
  return { folder, child: launchIn(folder, launch), since: Date.now(), part, planFile };
}

function engineRun(
  folder: string,
  planned: PlannedReuse & { readonly planFile: string; readonly part: string },
): Started | undefined {
  const child = launchPlannedEngineReuse(folder, planned);
  if (child === undefined) {
    return undefined;
  }
  child.unref();
  const { planFile, part } = planned;
  return { folder, child, since: Date.now(), part, planFile, kind: 'engine' };
}

function plannedFolder(part: string): string {
  return mkdtempSync(path.join(runTemporaryFolder(), `nitpicker-${part}-`));
}

/**
 * Starts a review run that waits for the module plan Gradle writes to `planFile` and builds its
 * request from it (`planned.json` holds the other inputs). It is used only once
 * `claimPlannedReview` finds that request equal to the one read from Gradle's report.
 */
export function startPlannedReview(planned: PlannedReuse, launch?: Launch): PlannedReview {
  const folder = plannedFolder(REVIEW_PART);
  const planFile = path.join(folder, GRADLE_PLAN_FILE);
  const key = `planned:${folder}`;
  const inputs = { ...planned, part: REVIEW_PART, planFile };
  const own = launch === undefined ? engineRun(folder, inputs) : undefined;
  const run = own ?? launchPlanned(folder, inputs, launch ?? ((at) => launchReuseProcess(at)));
  started.add(key, run);
  return { key, planFile };
}

/** The same for the reuse part, which reads the plan the review run was planned with. */
export function startPlannedReuse(
  { key, planFile }: PlannedReview,
  planned: PlannedReuse,
  launch?: Launch,
): void {
  const folder = plannedFolder(REUSE_PART);
  const inputs = { ...planned, part: REUSE_PART, planFile };
  const own = launch === undefined ? engineRun(folder, inputs) : undefined;
  const run = own ?? launchPlanned(folder, inputs, launch ?? ((at) => launchReuseProcess(at)));
  started.add(reuseKey(key), run);
}

function plannedRequest(run: Started): string | undefined {
  if (run.planFile === undefined || !existsSync(run.planFile)) {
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

function isOutdated({ folder }: Started, request: string): boolean {
  const stamps = path.join(folder, STAMPS_FILE);
  return (
    existsSync(stamps) && readFileSync(stamps, 'utf8') !== JSON.stringify(sourceStamps(request))
  );
}

function isUsable(run: Started, request: string): boolean {
  if (run.kind === 'engine') {
    return (
      run.planFile !== undefined && existsSync(run.planFile) && !isEngineRunOutdated(run, request)
    );
  }
  return plannedRequest(run) === request && !isOutdated(run, request);
}

function claim(key: string, request: string | undefined): void {
  const run = started.take(key);
  if (run === undefined) {
    return;
  }
  const free = request !== undefined && !started.has(request);
  if (free && isUsable(run, request)) {
    started.add(request, run);
    return;
  }
  stop(run);
}

/**
 * Keeps the planned review run as the ahead run of `request` when it computes exactly that
 * request from sources that are still the same, and stops it otherwise (no plan written, other
 * modules or roots, too few sources, generated sources).
 */
export function claimPlannedReview(key: string | undefined, request: string | undefined): void {
  if (key !== undefined) {
    claim(key, request);
  }
}

export function claimPlannedReuse(key: string | undefined, request: string | undefined): void {
  if (key !== undefined) {
    claim(reuseKey(key), request);
  }
}

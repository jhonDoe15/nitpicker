import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { fieldOf, optionalText } from '../../../../../shared/values/readers.mts';
import { launchReuseProcess } from '../reuse-ahead.mts';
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

function reuseKey(key: string): string {
  return `${REUSE_PART}:${key}`;
}

function launchPlanned(folder: string, planned: Planned, launch: Launch): Started {
  writeFileSync(path.join(folder, PLANNED_FILE), JSON.stringify(planned));
  const part = String(planned['part']);
  return { folder, child: launchIn(folder, launch), since: Date.now(), part };
}

function plannedFolder(part: string): string {
  return mkdtempSync(path.join(runTemporaryFolder(), `nitpicker-${part}-`));
}

/**
 * Starts a review run that waits for the module plan Gradle writes to `planFile` and builds its
 * request from it (`planned.json` holds the other inputs). It is used only once
 * `claimPlannedReview` finds that request equal to the one read from Gradle's report.
 */
export function startPlannedReview(
  planned: Planned,
  launch: Launch = launchReuseProcess,
): PlannedReview {
  const folder = plannedFolder(REVIEW_PART);
  const planFile = path.join(folder, GRADLE_PLAN_FILE);
  const key = `planned:${folder}`;
  started.add(key, launchPlanned(folder, { ...planned, part: REVIEW_PART, planFile }, launch));
  return { key, planFile };
}

/** The same for the reuse part, which reads the plan the review run was planned with. */
export function startPlannedReuse(
  { key, planFile }: PlannedReview,
  planned: Planned,
  launch: Launch = launchReuseProcess,
): void {
  const folder = plannedFolder(REUSE_PART);
  const run = launchPlanned(folder, { ...planned, part: REUSE_PART, planFile }, launch);
  started.add(reuseKey(key), run);
}

function planFileOf(folder: string): string | undefined {
  try {
    const planned: unknown = JSON.parse(readFileSync(path.join(folder, PLANNED_FILE), 'utf8'));
    return optionalText(fieldOf(planned, 'planFile'));
  } catch {
    return undefined;
  }
}

function plannedRequest(run: Started): string | undefined {
  const planFile = planFileOf(run.folder);
  if (planFile === undefined || !existsSync(planFile)) {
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

function claim(key: string, request: string | undefined): void {
  const run = started.take(key);
  if (run === undefined) {
    return;
  }
  const same = request !== undefined && !started.has(request) && plannedRequest(run) === request;
  if (same && !isOutdated(run, request)) {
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

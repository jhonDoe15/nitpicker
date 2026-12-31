import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { Socket } from 'node:net';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { withEngineSetting } from '../../../../../shared/engine/setting/engine-setting.mts';
import {
  fieldOf,
  listOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import type { JavaPolicy } from '../../../adapters/typed/java-values.mts';
import { reusePartFrom } from '../../../adapters/reuse/jvm-reuse-facts.mts';
import type { ReusePart } from '../../../adapters/reuse/jvm-reuse-types.mts';
import {
  answeredReuse,
  engineBaselineOf,
  NOTHING_REUSED,
  type ListedSource,
} from '../../../adapters/reuse/units/engine-reuse.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { runnerEnvironment } from '../../../maven/parallel/calls/call-environment.config.mts';
import {
  isRunning,
  pollsWhile,
  REQUEST_FILE,
  STAMPS_FILE,
  STATUS_FILE,
  type Started,
} from '../reuse-files.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { requestOf, REVIEW_PART, reviewInputsOf } from '../reuse-request.mts';
import {
  ENGINE_REVIEW_RULES,
  readReviewRows,
} from '../../../adapters/review-rules/engine-rows/review-rows.mts';
import { wordedReviewFindings } from '../../typed/source-rules.mts';
import type { JavaFinding } from '../../../adapters/typed/java-values.mts';

const COMMAND = 'java-reuse-ahead';
const IGNORED = 'ignore';
const CHECK_LIMIT_MS = 120_000;
const POLL_MS = 50;

type Engine = { readonly binary: string; readonly environment: NodeJS.ProcessEnv };

function engineFor(kotlin: boolean, policy: JavaPolicy): Engine | undefined {
  const environment = { ...runnerEnvironment() };
  const chosen = withEngineSetting(environment, policy.engineSetting);
  const binary = kotlin ? undefined : findEngine(chosen);
  return binary === undefined ? undefined : { binary, environment: chosen };
}

function engineSettings(policy: JavaPolicy) {
  const baseline = engineBaselineOf(policy);
  return {
    exceptions: policy.exceptions ?? [],
    exclude: textsOf(policy.exclude),
    analyzeGenerated: policy.analyzeGeneratedSources === true,
    ...(baseline === undefined ? {} : { baseline }),
  };
}

function launch(folder: string, { binary, environment }: Engine, request: unknown) {
  writeFileSync(path.join(folder, REQUEST_FILE), JSON.stringify(request));
  const child = spawn(binary, [COMMAND, folder], {
    stdio: ['pipe', IGNORED, IGNORED],
    env: environment,
    windowsHide: true,
  });
  child.on('error', () => undefined);
  for (const pipe of [child.stdin].filter((stream) => stream instanceof Socket)) {
    pipe.unref();
  }
  return child;
}

type Asked = {
  readonly projectRoot: string;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
  readonly asked: Readonly<Record<string, unknown>>;
};

/** What the engine is asked about a reuse or review request. */
function askedOf(request: string): Asked {
  const review = reviewInputsOf(request);
  const { projectRoot, kotlin, policy, projects } = review ?? requestOf(request);
  const settings =
    review === undefined
      ? engineSettings(policy)
      : { exclude: textsOf(policy.exclude), review: ENGINE_REVIEW_RULES };
  return { projectRoot, kotlin, policy, asked: { projectRoot, projects, ...settings } };
}

/** Starts the engine on a reuse or review request, or does nothing when only Node can compute it. */
export function launchEngineRun(folder: string, request: string): ChildProcess | undefined {
  const { kotlin, policy, asked } = askedOf(request);
  const engine = engineFor(kotlin, policy);
  return engine === undefined ? undefined : launch(folder, engine, asked);
}

type Planned = {
  readonly projectRoot: string;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
  readonly planFile: string;
  readonly part: string;
};

/** The same for a run planned before Gradle, which waits for the module plan Gradle writes. */
export function launchPlannedEngineReuse(
  folder: string,
  planned: Planned,
): ChildProcess | undefined {
  const { projectRoot, kotlin, policy, planFile, part } = planned;
  const engine = engineFor(kotlin, policy);
  return engine === undefined
    ? undefined
    : launch(folder, engine, {
        projectRoot,
        planFile,
        ...(part === REVIEW_PART
          ? { exclude: textsOf(policy.exclude), review: ENGINE_REVIEW_RULES }
          : engineSettings(policy)),
      });
}

function isCurrent(folder: string, request: string, engine: Engine): boolean {
  const asked = path.join(folder, 'actual.json');
  const answer = path.join(folder, 'same.json');
  writeFileSync(asked, JSON.stringify(askedOf(request).asked));
  const run = spawnSync(engine.binary, [COMMAND, folder, '--check', asked, '--out', answer], {
    env: engine.environment,
    stdio: IGNORED,
    windowsHide: true,
    timeout: CHECK_LIMIT_MS,
  });
  return run.status === 0 && readFileSync(answer, 'utf8') === 'true';
}

function selectedIn(folder: string): ListedSource[] {
  const selection = parseJson(readFileSync(path.join(folder, STAMPS_FILE), 'utf8'));
  return listOf(fieldOf(selection, 'files')).map((entry) => {
    const [file, module] = listOf(entry);
    return { file: textOf(file), module: textOf(module) };
  });
}

function isStillCurrent(folder: string, request: string): boolean {
  const { kotlin, policy } = askedOf(request);
  const engine = engineFor(kotlin, policy);
  return engine !== undefined && isCurrent(folder, request, engine);
}

function awaitStamps(run: Started): boolean {
  const stamps = path.join(run.folder, STAMPS_FILE);
  const status = path.join(run.folder, STATUS_FILE);
  for (const milliseconds of pollsWhile(
    () => !existsSync(stamps) && !existsSync(status) && isRunning(run),
    POLL_MS,
  )) {
    pause(milliseconds);
  }
  return existsSync(stamps);
}

/** Whether the run has read its sources and they are not the ones of `request`. Waits until it has read them. */
export function isEngineRunOutdated(run: Started, request: string): boolean {
  if (!awaitStamps(run)) {
    return false;
  }
  const { folder } = run;
  const current = attempt(() => isStillCurrent(folder, request));
  return !(current.ok && current.value);
}

/**
 * The reuse part from a finished engine run of `request`, worded here. Undefined when its sources or inputs are no
 * longer the ones of the request.
 */
export function engineReusePart({ folder }: Started, request: string): ReusePart | undefined {
  if (!isStillCurrent(folder, request)) {
    return undefined;
  }
  const options = requestOf(request);
  const sources = selectedIn(folder);
  const answer = path.join(folder, 'reuse.jsonl');
  return reusePartFrom(options.projectRoot, options, {
    sources,
    reuse: () => (sources.length === 0 ? NOTHING_REUSED : answeredReuse(answer)),
  });
}

/** The findings of the source rules from a finished engine run of `request`, worded here. */
export function engineReviewFindings(
  { folder }: Started,
  request: string,
): JavaFinding[] | undefined {
  const inputs = reviewInputsOf(request);
  if (inputs === undefined || !isStillCurrent(folder, request)) {
    return undefined;
  }
  const { projectRoot, ...options } = inputs;
  const answer = path.join(folder, 'reuse.jsonl');
  const listed = listOf(
    fieldOf(parseJson(readFileSync(path.join(folder, STAMPS_FILE), 'utf8')), 'files'),
  );
  return wordedReviewFindings(
    projectRoot,
    options,
    listed.length === 0 ? [] : readReviewRows(answer),
  );
}

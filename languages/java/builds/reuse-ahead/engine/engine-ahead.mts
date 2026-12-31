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
import { REQUEST_FILE, STAMPS_FILE, type Started } from '../reuse-files.mts';
import { requestOf } from '../reuse-request.mts';

const COMMAND = 'java-reuse-ahead';
const IGNORED = 'ignore';
const CHECK_LIMIT_MS = 120_000;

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

/** Starts the engine on a reuse request, or does nothing when only Node can compute it. */
export function launchEngineReuse(folder: string, request: string): ChildProcess | undefined {
  const { projectRoot, kotlin, projects, policy } = requestOf(request);
  const engine = engineFor(kotlin, policy);
  if (engine === undefined) {
    return undefined;
  }
  const asked = { projectRoot, projects, ...engineSettings(policy) };
  return launch(folder, engine, asked);
}

type Planned = {
  readonly projectRoot: string;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
  readonly planFile: string;
};

/** The same for a run planned before Gradle, which waits for the module plan Gradle writes. */
export function launchPlannedEngineReuse(
  folder: string,
  planned: Planned,
): ChildProcess | undefined {
  const { projectRoot, kotlin, policy, planFile } = planned;
  const engine = engineFor(kotlin, policy);
  return engine === undefined
    ? undefined
    : launch(folder, engine, { projectRoot, planFile, ...engineSettings(policy) });
}

function isCurrent(folder: string, request: string, engine: Engine): boolean {
  const { projectRoot, projects, policy } = requestOf(request);
  const asked = path.join(folder, 'actual.json');
  const answer = path.join(folder, 'same.json');
  writeFileSync(asked, JSON.stringify({ projectRoot, projects, ...engineSettings(policy) }));
  const run = spawnSync(engine.binary, [COMMAND, folder, '--check', asked, '--out', answer], {
    env: engine.environment,
    stdio: IGNORED,
    timeout: CHECK_LIMIT_MS,
    windowsHide: true,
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
  const { kotlin, policy } = requestOf(request);
  const engine = engineFor(kotlin, policy);
  return engine !== undefined && isCurrent(folder, request, engine);
}

/** Whether the run has read its sources and they are no longer the ones of `request`. */
export function isEngineRunOutdated({ folder }: Started, request: string): boolean {
  if (!existsSync(path.join(folder, STAMPS_FILE))) {
    return false;
  }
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

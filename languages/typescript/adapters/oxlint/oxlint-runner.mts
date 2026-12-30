import { rm } from 'node:fs/promises';
import path from 'node:path';
import { setImmediate } from 'node:timers/promises';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import type { TakeBeside } from '../eslint/carried/beside-lint.mts';
import type { LintEngineOptions, RunEslintCli } from '../lint-engine/typed/tools.mts';
import type { LintResult, OxlintPlan } from './plan/oxlint-shapes.mts';
import { finishedPlan, type StartedPlan, startedPlan } from './plan/planned-lint.mts';
import { lintUntilAccepted } from './run/attempts/accepted-lint.mts';
import { earlyLint, planWith } from './run/attempts/early-lint.mts';
import { type EngineLint, type StartedEngineLint, withEngineLint } from './run/engine-pass.mts';
import { importEngineRequests } from './run/requests/engine-requests.mts';
import type { NodeReplay } from './run/replay/node-replay.mts';
import { type WaitingEngine, withWaitingEngine } from './run/typed-sessions/waiting-engine.mts';
import { noteRefusedFiles } from './run/unanswered/unanswered-files.mts';
import { withoutNarrowedKeys } from './run/narrowed-keys/narrowed-keys.mts';
import type { Trace } from '../../../../shared/engine/engine-rows.mts';
import { mergeResults } from './run/merged-results.mts';
import { withTreeFile } from './stage/tree-file.mts';
import type { lintConfigs } from './run/stage-lint.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  directiveFilesOf,
  neutralizeInlineConfig,
  oxlintDirectiveLocations,
} from './stage/oxlint-directives.mts';
import { overlayMarkedFiles } from './stage/oxlint-inline-config.mts';
import { createStage, hideNestedTypeScriptConfigs } from './stage/oxlint-stage.mts';

type ReportSpawner = Parameters<typeof lintConfigs>[0]['spawnReport'];

type FirstReports = {
  readonly rows: NodeReplay['rows'];
  readonly results: readonly LintResult[];
};
/**
 * Hears what is known before the lint is over: first what oxlint's own rules found, then what the engine did, and
 * how to ask the engine about it on the program it still has open.
 */
export type FirstReportsListener = (
  reports: FirstReports,
  reportTypes?: WaitingEngine['reportTypes'],
) => unknown;

type StagedLint = {
  readonly options: LintEngineOptions;
  readonly environment: Environment;
  readonly projectConfigPath: string | undefined;
  readonly runEslintCli: RunEslintCli;
  readonly spawnReport?: ReportSpawner;
  readonly trace?: Trace | undefined;
  readonly parityOracle?: 'original-plugins' | undefined;
  readonly onFirstReports?: FirstReportsListener | undefined;
  readonly plan?: StartedPlan | undefined;
  readonly takeBeside?: TakeBeside | undefined;
};

type StartedLint = StagedLint & {
  readonly waiting: WaitingEngine | undefined;
  readonly plan: StartedPlan;
};

type PlannedLint = StartedLint & {
  readonly oxlintPlan: OxlintPlan;
  readonly requests: unknown;
  readonly files: readonly string[];
};

type Place = { readonly stage: string; readonly treeFile: string };

export function lintWithOxlint(request: StagedLint): Promise<LintResult[]> {
  const {
    options,
    environment,
    projectConfigPath,
    plan = startedPlan(options, environment),
  } = request;
  const { projectRoot, timeoutMs } = options;
  const { typedFiles } = plan;
  const hasQuestions = request.onFirstReports !== undefined;
  return withWaitingEngine(
    { projectRoot, projectConfigPath, environment, timeoutMs, typedFiles, hasQuestions },
    (waiting) => lintPlanned({ ...request, plan, waiting }),
  );
}

async function engineIsTold(): Promise<void> {
  await setImmediate();
}

async function lintPlanned(request: StartedLint): Promise<LintResult[]> {
  const [oxlintPlan, requests] = await Promise.all([
    finishedPlan(request.plan),
    importEngineRequests(),
  ]);
  const files = oxlintPlan.groups.flatMap((group) => group.files);
  const planned = { ...request, oxlintPlan, requests, files };
  return withEngineLint(enginePassOf(planned), async (engine) => {
    await engineIsTold();
    return onStage(planned, (place) => lintStage(planned, place, engine));
  });
}

async function onStage<Result>(
  { options, projectConfigPath, files }: PlannedLint,
  lint: (place: Place) => Promise<Result>,
): Promise<Result> {
  const { projectRoot } = options;
  const { root, stage } = createStage(projectRoot, projectConfigPath);
  trackTemporaryPath(root);
  try {
    if (projectConfigPath !== undefined) {
      hideNestedTypeScriptConfigs(stage, projectRoot, files);
    }
    overlayMarkedFiles({ stage, projectRoot, files });
    return await withTreeFile((treeFile) => lint({ stage, treeFile }));
  } finally {
    await rm(root, { recursive: true, force: true });
    untrackTemporaryPath(root);
  }
}

function enginePassOf(request: PlannedLint): Parameters<typeof withEngineLint>[0] {
  const { options, environment, projectConfigPath, trace, parityOracle } = request;
  return {
    plan: request.oxlintPlan,
    projectRoot: options.projectRoot,
    projectConfigPath,
    environment,
    timeoutMs: options.timeoutMs,
    trace,
    parityOracle,
    waiting: request.waiting,
    takeBeside: request.takeBeside,
    loadRequests: () => Promise.resolve(request.requests),
  };
}

async function lintStage(
  request: PlannedLint,
  { stage, treeFile }: Place,
  { expected, answer }: StartedEngineLint,
): Promise<LintResult[]> {
  const { options, oxlintPlan: plan, files, spawnReport, runEslintCli } = request;
  const { projectRoot, timeoutMs } = options;
  const inlineConfig = neutralizeInlineConfig(stage, projectRoot, plan.noInlineConfig);
  const directiveFiles = directiveFilesOf(projectRoot, files, plan.noInlineConfig);
  const neutralized = new Map([
    ...inlineConfig.neutralized,
    ...oxlintDirectiveLocations(directiveFiles),
  ]);
  const run = { stage, projectRoot, spawnReport, timeoutMs, neutralized, directiveFiles };
  const early = await earlyLint(expected, { ...run, plan, environment: request.environment });
  const { engine, closed } = await withFirstReports(request, early?.results ?? [], answer);
  const { replay, narrowedKeys, refused } = engine;
  const { results, residual } = await lintUntilAccepted({
    ...run,
    plan: planWith(plan, engine),
    replay,
    unfilteredKeys: engine.unfilteredKeys,
    runEslintCli,
    environment: engine.environment,
    treeFile,
    early,
  });
  await closed;
  const linted = withoutNarrowedKeys(results, narrowedKeys);
  return reportedResults([...linted, ...inlineConfig.results, ...residual], refused, projectRoot);
}

async function closedAfter(answers: unknown, { close }: WaitingEngine): Promise<void> {
  await Promise.allSettled([answers]);
  close();
}

async function withFirstReports(
  { onFirstReports, waiting }: PlannedLint,
  results: readonly LintResult[],
  answer: StartedEngineLint['answer'],
): Promise<{ readonly engine: EngineLint; readonly closed?: Promise<void> }> {
  const open = (await waiting?.staysOpen()) === true ? waiting : undefined;
  if (open === undefined) {
    onFirstReports?.({ rows: new Map(), results });
  }
  const engine = await answer;
  const rows = engine.replay?.rows ?? new Map();
  if (open === undefined) {
    onFirstReports?.({ rows, results: [] });
    return { engine };
  }
  const answers = onFirstReports?.({ rows, results }, open.reportTypes);
  return { engine, closed: closedAfter(answers, open) };
}

function reportedResults(
  results: LintResult[],
  refused: ReadonlyMap<string, string>,
  projectRoot: string,
): LintResult[] {
  const merged = mergeResults(results);
  noteRefusedFiles(refused, merged);
  return merged.map((result) => ({
    ...result,
    filePath: path.join(projectRoot, result.filePath),
  }));
}

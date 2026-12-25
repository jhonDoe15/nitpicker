import { rm } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import type { LintEngineOptions, RunEslintCli } from '../lint-engine/typed/tools.mts';
import {
  type LintResult,
  type NativeRules,
  type OxlintPlan,
  type Translation,
  planOf,
} from './plan/oxlint-shapes.mts';
import { withEngineLint } from './run/engine-pass.mts';
import { withoutNarrowedKeys } from './run/narrowed-keys/narrowed-keys.mts';
import { type NodeReplay, replayHook, withNodeReplay } from './run/replay/replay-pass.mts';
import { withTypedCoverage } from './plan/typed-groups.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import type { Trace } from '../../../../shared/engine/engine-rows.mts';
import { mergeResults, namingOf } from './run/merged-results.mts';
import { residualResults, residualRun } from './run/residual-run.mts';
import { stageTreeSeed, withTreeFile } from './stage/tree-file.mts';
import { type LintTiming, type StageRun, lintConfigs, settledBeside } from './run/stage-lint.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { hostedJson, oxlintBinary, spawnJson } from './oxlint-process.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  nativeRuleIndex,
  OXLINT_REJECTED_DEFAULT_RULES,
  PARITY_BRIDGED_RULES,
  type RejectedAttempt,
  rejectedAttempt,
  translatePlan,
} from './oxlint-translation.mts';
import {
  type DirectiveFile,
  directiveFilesOf,
  neutralizeInlineConfig,
  oxlintDirectiveLocations,
  rewriteDirectiveComments,
} from './stage/oxlint-directives.mts';
import { overlayMarkedFiles } from './stage/oxlint-inline-config.mts';
import {
  type StageConfig,
  createStage,
  hideNestedTypeScriptConfigs,
  writeStageConfigs,
} from './stage/oxlint-stage.mts';

type ReportSpawner = Parameters<typeof lintConfigs>[0]['spawnReport'];

type AttemptContext = LintTiming & {
  readonly plan: OxlintPlan;
  readonly stage: string;
  readonly projectRoot: string;
  readonly runEslintCli: RunEslintCli;
  readonly spawnReport?: ReportSpawner;
  readonly neutralized: ReadonlyMap<string, ReadonlySet<string>>;
  readonly directiveFiles: readonly DirectiveFile[];
  readonly native: { readonly nativeRules: NativeRules };
  readonly bridgedRules: ReadonlySet<string>;
  readonly residualRuns: Map<string, Promise<LintResult[]>>;
  readonly treeFile: string;
  readonly replay: NodeReplay | undefined;
  readonly unfilteredKeys: boolean;
};

type Accepted = { readonly results: LintResult[]; readonly residual: LintResult[] };

type Outcome = Accepted | RejectedAttempt;

const PLAN_PATH = fileURLToPath(checkoutModuleUrl(new URL('oxlint-plan.mjs', import.meta.url)));
const MAX_CONFIGURATION_ATTEMPTS = 20;

type StagedLint = {
  readonly options: LintEngineOptions;
  readonly environment: Environment;
  readonly projectConfigPath: string | undefined;
  readonly runEslintCli: RunEslintCli;
  readonly spawnReport?: ReportSpawner;
  readonly trace?: Trace | undefined;
  readonly parityOracle?: 'javascript-rules' | undefined;
};

export async function lintWithOxlint(request: StagedLint): Promise<LintResult[]> {
  const { options, environment, projectConfigPath } = request;
  const plan = await planFor(options, environment);
  const files = plan.groups.flatMap((group) => group.files);
  const { root, stage } = createStage(options.projectRoot, projectConfigPath);
  trackTemporaryPath(root);
  try {
    if (projectConfigPath !== undefined) {
      hideNestedTypeScriptConfigs(stage, options.projectRoot, files);
    }
    overlayMarkedFiles({ stage, projectRoot: options.projectRoot, files });
    return await withTreeFile((treeFile) =>
      lintStage({ ...request, plan, files, stage, treeFile }),
    );
  } finally {
    await rm(root, { recursive: true, force: true });
    untrackTemporaryPath(root);
  }
}

async function lintStage({
  options,
  environment,
  projectConfigPath,
  runEslintCli,
  spawnReport,
  trace,
  parityOracle,
  plan,
  files,
  stage,
  treeFile,
}: StagedLint & {
  readonly plan: OxlintPlan;
  readonly files: readonly string[];
  readonly stage: string;
  readonly treeFile: string;
}): Promise<LintResult[]> {
  const inlineConfig = neutralizeInlineConfig(stage, options.projectRoot, plan.noInlineConfig);
  const directiveFiles = directiveFilesOf(options.projectRoot, files, plan.noInlineConfig);
  const { projectRoot, timeoutMs } = options;
  const { results, residual, narrowedKeys } = await withEngineLint(
    { plan, projectRoot, projectConfigPath, environment, timeoutMs, trace, parityOracle },
    async (engine) => ({
      narrowedKeys: engine.narrowedKeys,
      ...(await lintUntilAccepted({
        plan: withNodeReplay(withTypedCoverage(plan, engine.coverage), engine.replay),
        replay: engine.replay,
        unfilteredKeys: engine.unfilteredKeys,
        stage,
        projectRoot,
        runEslintCli,
        spawnReport,
        environment: engine.environment,
        timeoutMs,
        neutralized: new Map([
          ...inlineConfig.neutralized,
          ...oxlintDirectiveLocations(directiveFiles),
        ]),
        directiveFiles,
        treeFile,
      })),
    }),
  );
  const linted = withoutNarrowedKeys(results, narrowedKeys);
  return mergeResults([...linted, ...inlineConfig.results, ...residual]).map((result) => ({
    ...result,
    filePath: path.join(options.projectRoot, result.filePath),
  }));
}

async function planFor(options: LintEngineOptions, environment: Environment): Promise<OxlintPlan> {
  return planOf(
    await hostedJson([PLAN_PATH, options.projectRoot, ...options.patterns], {
      cwd: options.projectRoot,
      env: environment,
      context: 'oxlint planning',
      timeoutMs: options.timeoutMs,
    }),
  );
}

async function lintUntilAccepted({
  plan,
  environment,
  ...run
}: Omit<AttemptContext, 'native' | 'bridgedRules' | 'residualRuns'>): Promise<Accepted> {
  const bridgedRules = new Set([...PARITY_BRIDGED_RULES, ...OXLINT_REJECTED_DEFAULT_RULES]);
  const context: AttemptContext = {
    plan,
    environment,
    ...run,
    native: { nativeRules: nativeRuleIndex(plan.nativeRules) },
    bridgedRules,
    residualRuns: new Map(),
  };
  const attempts = Array.from({ length: MAX_CONFIGURATION_ATTEMPTS }, () => context);
  for (const attempt of attempts) {
    const outcome = await lintAttempt(attempt);
    if (outcome.results !== undefined) {
      return outcome;
    }
    for (const ruleId of outcome.bridge) {
      bridgedRules.add(ruleId);
    }
  }
  throw new Error('oxlint rejected the lint configuration too many times');
}

async function lintAttempt({
  plan,
  stage,
  projectRoot,
  runEslintCli,
  residualRuns,
  native,
  bridgedRules,
  neutralized,
  directiveFiles,
  treeFile,
  environment,
  replay,
  ...run
}: AttemptContext): Promise<Outcome> {
  const translation = translatePlan(plan, { ...native, bridgedRules });
  const sampleFile = plan.groups[0]?.files[0];
  const configs = writeStageConfigs({ stage, translation });
  rewriteDirectiveComments({
    stage,
    projectRoot,
    directiveFiles,
    ruleNames: translation.ruleNames,
  });
  const listedEnvironment = { ...environment, ...stageTreeSeed({ stage, configs, treeFile }) };
  try {
    checkNativeConfigs({ stage, configs, sampleFile, environment: listedEnvironment, ...run });
  } catch (error) {
    return rejectedAttempt(error, translation.ruleNames, bridgedRules);
  }
  const naming = namingOf(plan, translation.ruleNames, neutralized);
  return lintBesideResidual({
    residual: () =>
      residualRun(residualRuns, translation.residual, () =>
        residualResults(projectRoot, translation.residual, {
          runEslintCli,
          replay: environment[ENGINE_FINDINGS_FILE],
        }),
      ),
    translation,
    bridgedRules,
    stage,
    configs,
    naming,
    environment: listedEnvironment,
    replay: replayHook({ stage, translation, naming, replay }),
    ...run,
  });
}

async function lintBesideResidual({
  residual,
  translation,
  bridgedRules,
  ...run
}: StageRun & {
  readonly residual: () => Promise<LintResult[]>;
  readonly translation: Translation;
  readonly bridgedRules: ReadonlySet<string>;
  readonly configs: readonly StageConfig[];
  readonly spawnReport?: ReportSpawner;
}): Promise<Outcome> {
  const [linted, residualOutcome] = await settledBeside(() => lintConfigs(run), residual, run);
  const attempt =
    linted.status === 'rejected'
      ? rejectedAttempt(linted.reason, translation.ruleNames, bridgedRules)
      : linted.value;
  if (residualOutcome.status === 'rejected') {
    throw residualOutcome.reason;
  }
  return Array.isArray(attempt) ? { results: attempt, residual: residualOutcome.value } : attempt;
}

function checkNativeConfigs({
  stage,
  configs,
  sampleFile,
  environment,
  timeoutMs,
}: LintTiming & {
  readonly stage: string;
  readonly configs: readonly StageConfig[];
  readonly sampleFile: string | undefined;
}): void {
  if (sampleFile === undefined) {
    return;
  }
  for (const { nativeConfigPath } of configs) {
    spawnJson(
      [
        oxlintBinary(),
        '--config',
        nativeConfigPath,
        '--format',
        'json',
        '--no-ignore',
        '--disable-nested-config',
        sampleFile,
      ],
      { cwd: stage, env: environment, context: 'oxlint', timeoutMs, acceptedStatuses: [0, 1] },
    );
  }
}

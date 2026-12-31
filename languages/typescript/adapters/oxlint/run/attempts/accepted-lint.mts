import { ENGINE_FINDINGS_FILE } from '../../../../../../shared/engine/engine-findings-file.mts';
import type { RunEslintCli } from '../../../lint-engine/typed/tools.mts';
import { oxlintCommand, spawnJson } from '../../oxlint-process.mts';
import {
  nativeRuleIndex,
  type RejectedAttempt,
  rejectedAttempt,
  translatePlan,
} from '../../oxlint-translation.mts';
import type {
  LintResult,
  NativeRules,
  OxlintPlan,
  Translation,
} from '../../plan/oxlint-shapes.mts';
import { type DirectiveFile, rewriteDirectiveComments } from '../../stage/oxlint-directives.mts';
import { type StageConfig, writeStageConfigs } from '../../stage/oxlint-stage.mts';
import { stageTreeSeed } from '../../stage/tree-file.mts';
import { namingOf } from '../merged-results.mts';
import { type NodeReplay, replayHook } from '../replay/replay-pass.mts';
import { residualResults, residualRun } from '../residual-run.mts';
import {
  coveredEarly,
  type LintTiming,
  type StageRun,
  lintConfigs,
  settledBeside,
} from '../stage-lint.mts';
import { type EarlyLint, firstBridgedRules, hasSameNames } from './early-lint.mts';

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
  readonly early: EarlyLint | undefined;
};

type Accepted = { readonly results: LintResult[]; readonly residual: LintResult[] };

type Outcome = Accepted | RejectedAttempt;

const MAX_CONFIGURATION_ATTEMPTS = 20;

/** Lints until oxlint takes the options of every rule left to it; those it refuses go to its plugin host. */
export async function lintUntilAccepted({
  plan,
  environment,
  ...run
}: Omit<AttemptContext, 'native' | 'bridgedRules' | 'residualRuns'>): Promise<Accepted> {
  const bridgedRules = firstBridgedRules();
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

function usableEarly(
  early: EarlyLint | undefined,
  ruleNames: EarlyLint['ruleNames'],
): EarlyLint | undefined {
  return early !== undefined && hasSameNames(early.ruleNames, ruleNames) ? early : undefined;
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
  early: firstRun,
  ...run
}: AttemptContext): Promise<Outcome> {
  const translation = translatePlan(plan, { ...native, bridgedRules });
  const sampleFile = plan.groups[0]?.files[0];
  const configs = writeStageConfigs({ stage, translation });
  const { ruleNames } = translation;
  const early = usableEarly(firstRun, ruleNames);
  const isRewritten = firstRun !== early;
  rewriteDirectiveComments({ stage, projectRoot, directiveFiles, ruleNames, isRewritten });
  const listed = { ...environment, ...stageTreeSeed({ stage, configs, treeFile }) };
  try {
    checkNativeConfigs({ stage, configs, early, sampleFile, environment: listed, ...run });
  } catch (error) {
    return rejectedAttempt(error, ruleNames, bridgedRules);
  }
  const naming = namingOf(plan, ruleNames, neutralized);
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
    environment: listed,
    replay: replayHook({ stage, translation, naming, replay, directiveFiles }),
    early,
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
  early,
  sampleFile,
  environment,
  timeoutMs,
}: LintTiming & {
  readonly stage: string;
  readonly configs: readonly StageConfig[];
  readonly early: EarlyLint | undefined;
  readonly sampleFile: string | undefined;
}): void {
  if (sampleFile === undefined) {
    return;
  }
  const unchecked = configs.filter(
    (config) => coveredEarly(early, config).size < config.files.length,
  );
  const { command, prefix } = oxlintCommand(environment);
  for (const { nativeConfigPath } of unchecked) {
    spawnJson(
      [
        ...prefix,
        '--config',
        nativeConfigPath,
        '--format',
        'json',
        '--no-ignore',
        '--disable-nested-config',
        sampleFile,
      ],
      {
        command,
        cwd: stage,
        env: environment,
        context: 'oxlint',
        timeoutMs,
        acceptedStatuses: [0, 1],
      },
    );
  }
}

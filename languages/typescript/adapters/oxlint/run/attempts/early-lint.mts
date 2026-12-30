import {
  nativeRuleIndex,
  OXLINT_REJECTED_DEFAULT_RULES,
  PARITY_BRIDGED_RULES,
  translatePlan,
} from '../../oxlint-translation.mts';
import type { LintResult, OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { withTypedCoverage } from '../../plan/typed-groups.mts';
import { type DirectiveFile, rewriteDirectiveComments } from '../../stage/oxlint-directives.mts';
import { writeStageConfigs } from '../../stage/oxlint-stage.mts';
import type { EngineLint } from '../engine-pass.mts';
import { namingOf } from '../merged-results.mts';
import { withNodeReplay } from '../replay/replay-pass.mts';
import { type EarlyResults, type LintTiming, lintConfigs } from '../stage-lint.mts';

type RuleNames = ReadonlyMap<string, string>;

export type EarlyLint = EarlyResults & {
  readonly ruleNames: RuleNames;
  readonly results: readonly LintResult[];
};

type EarlyRun = LintTiming & {
  readonly plan: OxlintPlan;
  readonly stage: string;
  readonly projectRoot: string;
  readonly neutralized: ReadonlyMap<string, ReadonlySet<string>>;
  readonly directiveFiles: readonly DirectiveFile[];
  readonly spawnReport?: Parameters<typeof lintConfigs>[0]['spawnReport'];
};

/** The rules that start out in oxlint's plugin host though oxlint has them. */
export function firstBridgedRules(): Set<string> {
  return new Set([...PARITY_BRIDGED_RULES, ...OXLINT_REJECTED_DEFAULT_RULES]);
}

export function hasSameNames(left: RuleNames, right: RuleNames): boolean {
  return (
    left.size === right.size && [...left].every(([name, ruleId]) => right.get(name) === ruleId)
  );
}

export function planWith(
  plan: OxlintPlan,
  { coverage, replay }: Pick<EngineLint, 'coverage' | 'replay'>,
): OxlintPlan {
  return withNodeReplay(withTypedCoverage(plan, coverage), replay);
}

/**
 * Runs oxlint's own rules while the engine is still at work, on the files that need no other rule from oxlint if the
 * engine answers for them. A failure is left to the passes that follow, which then run on every file.
 */
export async function earlyLint(
  expected: EngineLint | undefined,
  { plan, stage, projectRoot, neutralized, directiveFiles, ...run }: EarlyRun,
): Promise<EarlyLint | undefined> {
  if (expected === undefined) {
    return undefined;
  }
  const translation = translatePlan(planWith(plan, expected), {
    nativeRules: nativeRuleIndex(plan.nativeRules),
    bridgedRules: firstBridgedRules(),
  });
  const { ruleNames } = translation;
  const configs = writeStageConfigs({ stage, translation }).filter(
    ({ loadsPlugins, typeAware }) => !(loadsPlugins || typeAware),
  );
  rewriteDirectiveComments({ stage, projectRoot, directiveFiles, ruleNames, isRewritten: false });
  const naming = namingOf(plan, ruleNames, neutralized);
  const [linted] = await Promise.allSettled([
    lintConfigs({ ...run, stage, configs, naming, unfilteredKeys: expected.unfilteredKeys }),
  ]);
  if (linted.status === 'rejected') {
    return { ruleNames, results: [], covers: () => false, resultOf: () => [] };
  }
  const byFile = Map.groupBy(linted.value, ({ filePath }) => filePath);
  const ruleSets = new Map(configs.flatMap((config) => [...config.ruleSets]));
  return {
    ruleNames,
    results: linted.value,
    covers: (file, ruleSet) => ruleSet !== undefined && ruleSets.get(file) === ruleSet,
    resultOf: (file) => byFile.get(file) ?? [],
  };
}

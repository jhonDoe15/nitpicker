import {
  ENGINE_FINDINGS_FILE,
  findingsEnvironment,
} from '../../../../../../shared/engine/engine-findings-file.mts';
import type { Trace } from '../../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { LintEngineOptions, RunEslintCli } from '../../../lint-engine/typed/tools.mts';
import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { planFor } from '../../plan/planned-lint.mts';
import { withEngineLint } from '../engine-pass.mts';
import { isOwnRule } from './decorations/replayed-rules.mts';

type EslintLint = {
  readonly options: LintEngineOptions;
  readonly environment: Environment;
  readonly projectConfigPath: string | undefined;
  readonly runEslintCli: RunEslintCli;
  readonly trace?: Trace | undefined;
};

function withOwnRulesOnly(plan: OxlintPlan): OxlintPlan {
  return {
    ...plan,
    groups: plan.groups.map((group) => ({
      ...group,
      rules: Object.fromEntries(
        Object.entries(group.rules).filter(([ruleId]) => isOwnRule(ruleId)),
      ),
    })),
    typedPluginRules: plan.typedPluginRules.filter(isOwnRule),
  };
}

/** Lints with ESLint alone, after the engine answered nitpicker's own rules, which ESLint then reports. */
export async function lintWithEslint({
  options,
  environment,
  projectConfigPath,
  runEslintCli,
  trace,
}: EslintLint): Promise<unknown> {
  const { projectRoot, timeoutMs, patterns } = options;
  const plan = withOwnRulesOnly(await planFor(options, environment));
  return withEngineLint(
    { plan, projectRoot, projectConfigPath, environment, timeoutMs, trace },
    async ({ answer }) => {
      const { [ENGINE_FINDINGS_FILE]: replay } = (await answer).environment;
      return runEslintCli(patterns, findingsEnvironment(replay));
    },
  );
}

import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { LintEngineOptions } from '../../lint-engine/typed/tools.mts';
import { hostedJson } from '../oxlint-process.mts';
import { isOwnRule } from '../run/replay/decorations/replayed-rules.mts';
import { isTypeScriptFile } from './early/early-types.mts';
import { type OxlintPlan, planOf } from './oxlint-shapes.mts';
import { ownPolicyPlan } from './own-policy/own-policy-plan.mts';
import { isShippedPolicy } from './own-policy/shipped-policy.mts';

const PLAN_PATH = fileURLToPath(checkoutModuleUrl(new URL('../oxlint-plan.mjs', import.meta.url)));

export async function planFor(
  { projectRoot, patterns, timeoutMs }: LintEngineOptions,
  environment: Environment,
): Promise<OxlintPlan> {
  return planOf(
    isShippedPolicy(environment)
      ? await ownPolicyPlan({ root: projectRoot, patterns, environment })
      : await hostedJson([PLAN_PATH, projectRoot, ...patterns], {
          cwd: projectRoot,
          env: environment,
          context: 'oxlint planning',
          timeoutMs,
        }),
  );
}

/**
 * A plan on its way, for a caller that has other work before it reads it with `finishedPlan`. `typedFiles` is how many
 * TypeScript files the lint has when a rule that asks the engine about types is on, and undefined otherwise.
 */
export type StartedPlan = {
  readonly settled: Promise<[PromiseSettledResult<OxlintPlan>]>;
  readonly typedFiles: Promise<number | undefined>;
};

async function typedFilesOf(settled: StartedPlan['settled']): Promise<number | undefined> {
  const [plan] = await settled;
  if (plan.status === 'rejected') {
    return undefined;
  }
  const { typedPluginRules, groups } = plan.value;
  return typedPluginRules.some(isOwnRule)
    ? groups.flatMap(({ files }) => files.filter(isTypeScriptFile)).length
    : undefined;
}

export function startedPlan(options: LintEngineOptions, environment: Environment): StartedPlan {
  const settled = Promise.allSettled([planFor(options, environment)]);
  return { settled, typedFiles: typedFilesOf(settled) };
}

export async function finishedPlan({ settled }: StartedPlan): Promise<OxlintPlan> {
  const [plan] = await settled;
  if (plan.status === 'rejected') {
    throw plan.reason;
  }
  return plan.value;
}

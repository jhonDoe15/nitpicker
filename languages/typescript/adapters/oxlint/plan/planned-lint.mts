import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { LintEngineOptions } from '../../lint-engine/typed/tools.mts';
import { hostedJson } from '../oxlint-process.mts';
import { announcedFiles } from './early/early-types.mts';
import { type OxlintPlan, planOf } from './oxlint-shapes.mts';

const PLAN_PATH = fileURLToPath(checkoutModuleUrl(new URL('../oxlint-plan.mjs', import.meta.url)));

export async function planFor(
  options: LintEngineOptions,
  environment: Environment,
  onFirstOutput?: (start: string) => void,
): Promise<OxlintPlan> {
  return planOf(
    await hostedJson([PLAN_PATH, options.projectRoot, ...options.patterns], {
      cwd: options.projectRoot,
      env: environment,
      context: 'oxlint planning',
      timeoutMs: options.timeoutMs,
      onFirstOutput,
    }),
  );
}

/**
 * A plan on its way, for a caller that has other work before it reads it with `finishedPlan`. `typedFiles` is there
 * earlier: how many TypeScript files the lint has, once a rule that asks the engine about types is known to be on for
 * one of its files, and undefined when the plan ends without such a rule.
 */
export type StartedPlan = {
  readonly settled: Promise<[PromiseSettledResult<OxlintPlan>]>;
  readonly typedFiles: Promise<number | undefined>;
};

export function startedPlan(options: LintEngineOptions, environment: Environment): StartedPlan {
  const announced = Promise.withResolvers<number | undefined>();
  const settled = Promise.allSettled([
    planFor(options, environment, (start) => {
      announced.resolve(announcedFiles(start));
    }),
  ]);
  return {
    settled,
    typedFiles: Promise.race([announced.promise, settled.then(() => undefined)]),
  };
}

export async function finishedPlan({ settled }: StartedPlan): Promise<OxlintPlan> {
  const [plan] = await settled;
  if (plan.status === 'rejected') {
    throw plan.reason;
  }
  return plan.value;
}

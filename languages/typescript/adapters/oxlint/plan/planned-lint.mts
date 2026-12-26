import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { LintEngineOptions } from '../../lint-engine/typed/tools.mts';
import { hostedJson } from '../oxlint-process.mts';
import { type OxlintPlan, planOf } from './oxlint-shapes.mts';

const PLAN_PATH = fileURLToPath(checkoutModuleUrl(new URL('../oxlint-plan.mjs', import.meta.url)));

export async function planFor(
  options: LintEngineOptions,
  environment: Environment,
): Promise<OxlintPlan> {
  return planOf(
    await hostedJson([PLAN_PATH, options.projectRoot, ...options.patterns], {
      cwd: options.projectRoot,
      env: environment,
      context: 'oxlint planning',
      timeoutMs: options.timeoutMs,
    }),
  );
}

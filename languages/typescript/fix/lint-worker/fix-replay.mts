import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { engineReplay } from '../../adapters/oxlint/run/engine-pass.mts';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { fixesOnEngine } from '../../preset/eslint-plugin/engine/engine-requests.mts';
import { type FixOffer, fixPlanner } from './fix-plan.mts';
import { selectedRulesOf } from './fix-selection.mts';
import { isRuleSelected } from '../suggestions/typed/suggestion-views.mts';

export type FixReplay = (
  files: readonly string[],
  directory: string,
) => Promise<string | undefined>;

const PROJECT_CONFIG = 'NITPICKER_DIFF_ESLINT_PROJECT_CONFIG';
const TYPED_SWITCH = 'NITPICKER_TYPED_LINT_ENGINE';
const ALWAYS = 'always';

export type ReplayTools = {
  readonly configPath: string;
  readonly replay: typeof engineReplay;
};

const WRAPPER_CONFIG_PATH = fileURLToPath(
  checkoutModuleUrl(new URL('../../adapters/eslint-wrapper.config.mjs', import.meta.url)),
);

const ENGINE_TOOLS: ReplayTools = { configPath: WRAPPER_CONFIG_PATH, replay: engineReplay };

export function fixesInJavaScript(
  selected: readonly string[],
): (ruleId: string, offer: FixOffer) => boolean {
  return (ruleId, offer) => {
    if (fixesOnEngine(ruleId)) {
      return false;
    }
    return selected.length === 0
      ? offer === 'code' || isRuleSelected(ruleId, [])
      : selected.includes(ruleId);
  };
}

export function fixReplay(
  projectRoot: string,
  environment: Environment,
  { configPath, replay }: ReplayTools = ENGINE_TOOLS,
): FixReplay {
  if (findEngine(environment) === undefined) {
    return () => Promise.resolve(undefined);
  }
  const plan = fixPlanner({
    projectRoot,
    configPath,
    inJavaScript: fixesInJavaScript(selectedRulesOf(environment)),
  });
  return async (files, directory) => {
    const planned = await plan(files.map((file) => path.posix.normalize(file)));
    const { value: engine, failures } = await withEngineNotices(() =>
      replay({
        plan: planned,
        projectRoot,
        projectConfigPath: environment[PROJECT_CONFIG],
        environment: { ...environment, [TYPED_SWITCH]: environment[TYPED_SWITCH] ?? ALWAYS },
        timeoutMs: undefined,
        directory,
      }),
    );
    return failures.length > 0 ? undefined : engine.environment[ENGINE_FINDINGS_FILE];
  };
}

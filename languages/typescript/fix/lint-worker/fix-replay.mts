import path from 'node:path';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { engineReplay } from '../../adapters/oxlint/run/engine-pass.mts';
import { isOwnRule } from '../../adapters/oxlint/run/replay/decorations/replayed-rules.mts';
import { type FixOffer, fixPlanner } from './fix-plan.mts';
import { selectedRulesOf } from './fix-selection.mts';
import { isRuleSelected } from '../suggestions/suggestion-rules.mts';

export type FixReplay = (
  files: readonly string[],
  directory: string,
) => Promise<string | undefined>;

const PROJECT_CONFIG = 'NITPICKER_DIFF_ESLINT_PROJECT_CONFIG';

type FixProject = {
  readonly projectRoot: string;
  readonly configPath: string;
  readonly environment: Environment;
};

export function fixesInJavaScript(
  selected: readonly string[],
): (ruleId: string, offer: FixOffer) => boolean {
  return (ruleId, offer) => {
    if (isOwnRule(ruleId)) {
      return false;
    }
    return selected.length === 0
      ? offer === 'code' || isRuleSelected(ruleId, [])
      : selected.includes(ruleId);
  };
}

export function fixReplay(
  { projectRoot, configPath, environment }: FixProject,
  replay: typeof engineReplay = engineReplay,
): FixReplay {
  const plan = fixPlanner({
    projectRoot,
    configPath,
    environment,
    inJavaScript: fixesInJavaScript(selectedRulesOf(environment)),
  });
  return async (files, directory) => {
    const planned = await plan(files.map((file) => path.posix.normalize(file)));
    const engine = await replay({
      plan: planned,
      projectRoot,
      projectConfigPath: environment[PROJECT_CONFIG],
      environment,
      timeoutMs: undefined,
      directory,
    });
    return engine.environment[ENGINE_FINDINGS_FILE];
  };
}

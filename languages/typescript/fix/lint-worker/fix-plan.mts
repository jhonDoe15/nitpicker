import type { Environment } from '../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import type { ConfigData } from '../../adapters/oxlint/plan/config-data/config-data.mts';
import { evaluatedConfig } from '../../adapters/oxlint/plan/config-data/evaluated-config.mts';
import { withReplayDecorations } from '../../adapters/oxlint/plan/decorations/group-decorations.mts';
import { configPlan } from '../../adapters/oxlint/plan/engine-plan.mts';
import type { OxlintPlan } from '../../adapters/oxlint/plan/oxlint-shapes.mts';

export type FixOffer = 'code' | 'suggestions';

function offeredFixes(rule: unknown): FixOffer | undefined {
  const meta = fieldOf(rule, 'meta');
  if (typeof fieldOf(meta, 'fixable') === 'string') {
    return 'code';
  }
  return fieldOf(meta, 'hasSuggestions') === true ? 'suggestions' : undefined;
}

export type FixPlanSource = {
  readonly projectRoot: string;
  readonly configPath: string;
  readonly environment: Environment;
  readonly inJavaScript: (ruleId: string, offer: FixOffer) => boolean;
};

export function fixPlanner({
  projectRoot,
  configPath,
  environment,
  inJavaScript,
}: FixPlanSource): (files: readonly string[]) => Promise<OxlintPlan> {
  const loaded: { config: Promise<ConfigData> | undefined } = { config: undefined };
  function evaluated(): Promise<ConfigData> {
    loaded.config ??= evaluatedConfig(projectRoot, configPath, {});
    return loaded.config;
  }
  return async (files) => {
    const { textFor, definition } = await evaluated();
    const planned = await configPlan({ root: projectRoot, environment }, files, textFor(files));
    function kept(ruleId: string): boolean {
      const offer = offeredFixes(definition(ruleId));
      return offer === undefined || !inJavaScript(ruleId, offer);
    }
    return {
      ...planned,
      groups: planned.groups.map((group) => ({
        ...withReplayDecorations(group, definition),
        rules: Object.fromEntries(Object.entries(group.rules).filter(([ruleId]) => kept(ruleId))),
      })),
      nativeRules: [],
    };
  };
}

import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { filePlan, ruleDefinition } from '../../adapters/oxlint/oxlint-plan.mts';
import { configResolver } from '../../adapters/oxlint/plan/configs/config-resolver.mts';
import { type OxlintPlan, planOf } from '../../adapters/oxlint/plan/oxlint-shapes.mts';

type ConfigOf = (file: string) => Promise<unknown>;

const wrapperConfigPath = fileURLToPath(
  checkoutModuleUrl(new URL('../../adapters/eslint-wrapper.config.mjs', import.meta.url)),
);

function offersFixes(config: unknown, ruleId: string): boolean {
  const meta = fieldOf(ruleDefinition(config, ruleId), 'meta');
  return fieldOf(meta, 'fixable') !== undefined || fieldOf(meta, 'hasSuggestions') === true;
}

function noting(configOf: ConfigOf, fixing: Set<string>): ConfigOf {
  const seen = new WeakSet<object>();
  return async (file) => {
    const config = await configOf(file);
    if (typeof config === 'object' && config !== null && !seen.has(config)) {
      seen.add(config);
      for (const ruleId of Object.keys(fieldsOf(fieldOf(config, 'rules')))) {
        if (offersFixes(config, ruleId)) {
          fixing.add(ruleId);
        }
      }
    }
    return config;
  };
}

export function fixPlanner(
  projectRoot: string,
  onEngine: (ruleId: string) => boolean,
): () => Promise<OxlintPlan> {
  const fixing = new Set<string>();
  const resolver = configResolver(projectRoot, wrapperConfigPath).then((configOf) =>
    noting(configOf, fixing),
  );
  const kept = (ruleId: string) => !fixing.has(ruleId) || onEngine(ruleId);
  return async () => {
    const planned = await filePlan(projectRoot, [], () => resolver);
    return planOf({
      ...planned,
      groups: planned.groups.map((group) => ({
        ...group,
        rules: Object.fromEntries(Object.entries(group.rules).filter(([ruleId]) => kept(ruleId))),
      })),
      nativeRules: [],
    });
  };
}

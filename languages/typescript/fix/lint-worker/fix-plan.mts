import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { listedFilePlan, ruleDefinition } from '../../adapters/oxlint/oxlint-plan.mts';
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

function noteFixing(config: unknown, fixing: Set<string>): void {
  for (const ruleId of Object.keys(fieldsOf(fieldOf(config, 'rules')))) {
    if (offersFixes(config, ruleId)) {
      fixing.add(ruleId);
    }
  }
}

function noting(configOf: ConfigOf, fixing: Set<string>): ConfigOf {
  const seen = new WeakSet<object>();
  return async (file) => {
    const config = await configOf(file);
    if (typeof config === 'object' && config !== null && !seen.has(config)) {
      seen.add(config);
      noteFixing(config, fixing);
    }
    return config;
  };
}

async function notingResolver(projectRoot: string, fixing: Set<string>): Promise<ConfigOf> {
  return noting(await configResolver(projectRoot, wrapperConfigPath), fixing);
}

export function fixPlanner(
  projectRoot: string,
  onEngine: (ruleId: string) => boolean,
): (files: readonly string[]) => Promise<OxlintPlan> {
  const fixing = new Set<string>();
  const resolver = notingResolver(projectRoot, fixing);
  function kept(ruleId: string): boolean {
    return !fixing.has(ruleId) || onEngine(ruleId);
  }
  return async (files) => {
    const planned = await listedFilePlan(projectRoot, files, () => resolver);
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

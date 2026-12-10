import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { listedFilePlan, ruleDefinition } from '../../adapters/oxlint/oxlint-plan.mts';
import { configResolver } from '../../adapters/oxlint/plan/configs/config-resolver.mts';
import { type OxlintPlan, planOf } from '../../adapters/oxlint/plan/oxlint-shapes.mts';

type ConfigOf = (file: string) => Promise<unknown>;

function offersFixes(config: unknown, ruleId: string): boolean {
  const meta = fieldOf(ruleDefinition(config, ruleId), 'meta');
  return typeof fieldOf(meta, 'fixable') === 'string' || fieldOf(meta, 'hasSuggestions') === true;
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

async function notingResolver(
  projectRoot: string,
  configPath: string,
  fixing: Set<string>,
): Promise<ConfigOf> {
  return noting(await configResolver(projectRoot, configPath), fixing);
}

export type FixPlanSource = {
  readonly projectRoot: string;
  readonly configPath: string;
  readonly onEngine: (ruleId: string) => boolean;
};

export function fixPlanner({
  projectRoot,
  configPath,
  onEngine,
}: FixPlanSource): (files: readonly string[]) => Promise<OxlintPlan> {
  const fixing = new Set<string>();
  const resolver = notingResolver(projectRoot, configPath, fixing);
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

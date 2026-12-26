import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { listedFilePlan, ruleDefinition } from '../../adapters/oxlint/oxlint-plan.mts';
import { configResolver } from '../../adapters/oxlint/plan/configs/config-resolver.mts';
import { type OxlintPlan, planOf } from '../../adapters/oxlint/plan/oxlint-shapes.mts';

type ConfigOf = (file: string) => Promise<unknown>;

export type FixOffer = 'code' | 'suggestions';

type Fixing = Map<string, FixOffer>;

function offeredFixes(config: unknown, ruleId: string): FixOffer | undefined {
  const meta = fieldOf(ruleDefinition(config, ruleId), 'meta');
  if (typeof fieldOf(meta, 'fixable') === 'string') {
    return 'code';
  }
  return fieldOf(meta, 'hasSuggestions') === true ? 'suggestions' : undefined;
}

function noteFixing(config: unknown, fixing: Fixing): void {
  for (const ruleId of Object.keys(fieldsOf(fieldOf(config, 'rules')))) {
    const offer = offeredFixes(config, ruleId);
    if (offer !== undefined && fixing.get(ruleId) !== 'code') {
      fixing.set(ruleId, offer);
    }
  }
}

function noting(configOf: ConfigOf, fixing: Fixing): ConfigOf {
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

export type FixPlanSource = {
  readonly projectRoot: string;
  readonly configPath: string;
  readonly inJavaScript: (ruleId: string, offer: FixOffer) => boolean;
};

export function fixPlanner({
  projectRoot,
  configPath,
  inJavaScript,
}: FixPlanSource): (files: readonly string[]) => Promise<OxlintPlan> {
  const fixing: Fixing = new Map();
  const loaded: { resolver: Promise<ConfigOf> | undefined } = { resolver: undefined };
  async function notingResolver(): Promise<ConfigOf> {
    return noting(await configResolver(projectRoot, configPath), fixing);
  }
  function resolver(): Promise<ConfigOf> {
    loaded.resolver ??= notingResolver();
    return loaded.resolver;
  }
  function kept(ruleId: string): boolean {
    const offer = fixing.get(ruleId);
    return offer === undefined || !inJavaScript(ruleId, offer);
  }
  return async (files) => {
    const planned = await listedFilePlan(projectRoot, files, resolver);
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

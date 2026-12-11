import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { checkoutModuleUrl } from '../../../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { PlanGroup } from '../../plan/oxlint-shapes.mts';
import type { NodeReplay } from '../replay/node-replay.mts';

export type EngineRequests = {
  readonly engineRuleName: (ruleId: string) => string;
  readonly engineSettings: (request: {
    readonly rules: Readonly<Record<string, unknown>>;
    readonly filename: string;
    readonly chosen: ReadonlySet<string>;
    readonly project: { readonly root: string; readonly environment: Environment };
  }) => string[];
  readonly runsOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly isTypedOnEngine: (ruleId: string) => boolean;
  readonly isTestingLibraryRuleOnEngine: (ruleId: string) => boolean;
  readonly isReactXRuleOnEngine: (ruleId: string) => boolean;
  readonly conditionsHold: NodeReplay['conditionsHold'];
  readonly isRegexpRuleOnEngine: (entry: readonly [string, unknown]) => boolean;
  readonly regexpSettings: (group: PlanGroup, chosen: ReadonlySet<string>) => string[];
};

const REQUESTS_MODULE = '../../../../preset/eslint-plugin/engine/engine-requests.mjs';

function isEngineRequests(value: unknown): value is EngineRequests {
  return [
    'engineRuleName',
    'engineSettings',
    'runsOnEngine',
    'isTypedOnEngine',
    'isTestingLibraryRuleOnEngine',
    'isReactXRuleOnEngine',
    'conditionsHold',
    'isRegexpRuleOnEngine',
    'regexpSettings',
  ].every((name) => typeof fieldOf(value, name) === 'function');
}

export function importEngineRequests(): Promise<unknown> {
  return import(checkoutModuleUrl(new URL(REQUESTS_MODULE, import.meta.url)).href);
}

export async function engineRequests(load: () => Promise<unknown>): Promise<EngineRequests> {
  const loaded = await load();
  if (!isEngineRequests(loaded)) {
    throw new Error(`${REQUESTS_MODULE} does not export the engine requests`);
  }
  return loaded;
}

/** The regexp rules every group gives in a form the engine runs: the engine runs those, the plugin the rest. */
export function regexpRulesOnEngine(
  groups: readonly PlanGroup[],
  { isRegexpRuleOnEngine }: EngineRequests,
): string[] {
  const entries = groups.flatMap((group) => Object.entries(group.rules));
  const regexp = entries.filter(([ruleId]) => ruleId.startsWith('regexp/'));
  const javascript = new Set(
    regexp.filter((entry) => !isRegexpRuleOnEngine(entry)).map(([ruleId]) => ruleId),
  );
  return [...new Set(regexp.map(([ruleId]) => ruleId))].filter((id) => !javascript.has(id));
}

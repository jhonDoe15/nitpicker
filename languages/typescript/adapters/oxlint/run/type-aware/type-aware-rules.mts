import path from 'node:path';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldsOf, parseJson, textOf } from '../../../../../../shared/values/readers.mts';
import { nativeRuleIndex, oxlintSetting, translateRule } from '../../oxlint-translation.mts';
import type { NativeRules, OxlintPlan, PlanGroup } from '../../plan/oxlint-shapes.mts';
import { passLinterOf } from '../../programs/typed-linter/typed-linter-choice.mts';
import { typeAwareRequests } from './rule-options.mts';

/** The engine rule that runs typescript-eslint's rules that need types, as the linter inside tsrs has them. */
export const TYPE_AWARE_RULE = '_TypeAware';

const SETTING = 'type-aware';
const LINTER_SCOPE = 'typescript/';
const TSRS = 'tsrs';

/** The rules the engine answers in place of the type-aware pass, and what it is told about each group. */
export type TypeAwareRules = {
  readonly ids: ReadonlySet<string>;
  readonly files: ReadonlySet<string>;
  readonly settings: ReadonlyMap<PlanGroup, string>;
};

type Request = {
  readonly plan: OxlintPlan;
  readonly directory: string;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
};

type GroupRules = {
  readonly group: PlanGroup;
  readonly ids: readonly string[];
  readonly key: string;
};

export const NO_TYPE_AWARE_RULES: TypeAwareRules = {
  ids: new Set(),
  files: new Set(),
  settings: new Map(),
};

function groupRules(nativeRules: NativeRules, group: PlanGroup): GroupRules {
  const typed = Object.entries(group.rules).flatMap(([ruleId, setting]) => {
    const { name, typeAware } = translateRule(ruleId, { nativeRules });
    return typeAware && name.startsWith(LINTER_SCOPE)
      ? [{ ruleId, name, setting: oxlintSetting(name, setting) }]
      : [];
  });
  return {
    group,
    ids: typed.map(({ ruleId }) => ruleId),
    key: JSON.stringify(Object.fromEntries(typed.map(({ name, setting }) => [name, setting]))),
  };
}

async function requestsOf(
  keys: readonly string[],
  { directory, ...lint }: Request,
): Promise<ReadonlyMap<string, string> | undefined> {
  const ruleSets = keys.map((key) => fieldsOf(parseJson(key)));
  const [requests] = await Promise.allSettled([
    typeAwareRequests(path.join(directory, SETTING), ruleSets, lint),
  ]);
  if (requests.status === 'rejected') {
    return undefined;
  }
  const answered = keys.flatMap((key, index) => {
    const request = requests.value[index];
    return request === undefined ? [] : [[key, request] as const];
  });
  return answered.length === keys.length ? new Map(answered) : undefined;
}

/**
 * The type-aware rules of a plan that the linter inside tsrs would run, which the engine runs on the program it has
 * loaded anyway. Nothing when that linter is not the one of the run, or when oxlint refuses the options of a rule: the
 * type-aware pass then runs, and says what is wrong.
 */
export async function typeAwareRulesOf(request: Request): Promise<TypeAwareRules> {
  const { plan, environment } = request;
  const nativeRules = nativeRuleIndex(plan.nativeRules);
  const typed = plan.groups
    .map((group) => groupRules(nativeRules, group))
    .filter(({ ids }) => ids.length > 0);
  const isLinter = passLinterOf({ environment, unfilteredKeys: false }).name === TSRS;
  if (typed.length === 0 || !isLinter) {
    return NO_TYPE_AWARE_RULES;
  }
  const requests = await requestsOf([...new Set(typed.map(({ key }) => key))], request);
  if (requests === undefined) {
    return NO_TYPE_AWARE_RULES;
  }
  return {
    ids: new Set(typed.flatMap(({ ids }) => ids)),
    files: new Set(typed.flatMap(({ group }) => group.files)),
    settings: new Map(
      typed.map(({ group, key }) => [group, `${SETTING}=${textOf(requests.get(key))}`]),
    ),
  };
}

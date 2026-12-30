import type { Trace } from '../../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';
import type { TakeBeside } from '../../../eslint/carried/standards/beside-lint.mts';
import { residualRulesOf, typedGroups } from '../../plan/typed-groups.mts';
import { filesToNarrow } from '../narrowed-keys/narrowed-keys.mts';
import { isOwnRule } from '../replay/decorations/replayed-rules.mts';
import { testingLibraryOnEngine } from '../testing-library/testing-library-scope.mts';
import {
  hasProjectConfig,
  type TypesSource,
  typesSource,
} from '../typed-sessions/types-source.mts';
import type { WaitingEngine } from '../typed-sessions/waiting-engine.mts';
import { NO_TYPE_AWARE_RULES, type TypeAwareRules } from '../type-aware/type-aware-rules.mts';
import {
  type EngineRequests,
  pluginRulesOnEngine,
  thirdPartyRulesOnEngine,
} from './engine-requests.mts';

export type EnginePass = {
  readonly plan: OxlintPlan;
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
  readonly directory: string;
  readonly requests: EngineRequests;
  readonly trace?: Trace | undefined;
  readonly parityOracle?: 'original-plugins' | undefined;
  readonly next?: 'oxlint';
  readonly waiting?: WaitingEngine | undefined;
  readonly takeBeside?: TakeBeside | undefined;
};

export type EngineRules = {
  readonly ids: readonly string[];
  readonly testingLibrary: boolean;
  readonly types: TypesSource | undefined;
  readonly lacksCompiler: boolean;
  readonly typedFiles: ReadonlySet<string>;
  readonly narrowedFiles: ReadonlySet<string>;
  readonly unfilteredKeys: boolean;
  readonly typeAware: TypeAwareRules;
};

function pluginRules({ groups }: OxlintPlan, requests: EngineRequests): string[] {
  const ruleIds = groups.flatMap((group) => Object.keys(group.rules));
  return [
    ...pluginRulesOnEngine(groups, requests),
    ...new Set(ruleIds.filter(requests.isReactXRuleOnEngine)),
    ...thirdPartyRulesOnEngine(groups, requests),
  ];
}

function testingLibraryRules({ groups }: OxlintPlan, requests: EngineRequests): string[] {
  return groups
    .flatMap((group) => Object.keys(group.rules))
    .filter(requests.isTestingLibraryRuleOnEngine);
}

function filesWith(types: TypesSource | undefined, files: Iterable<string>): ReadonlySet<string> {
  return new Set(types === undefined ? [] : files);
}

export function engineRulesOf(
  pass: EnginePass,
  typeAware: TypeAwareRules = NO_TYPE_AWARE_RULES,
): EngineRules {
  const { plan, requests } = pass;
  const testingLibrary = testingLibraryOnEngine(plan.groups);
  const library = testingLibrary ? testingLibraryRules(plan, requests) : [];
  const plugin = pluginRules(plan, requests);
  const groups = typedGroups(plan, new Set(plugin.filter(requests.isTypedOnEngine)));
  const wanted = new Set(groups.flatMap(residualRulesOf(plan)));
  const ownOnly = pass.parityOracle === 'original-plugins';
  const keyed =
    pass.next === 'oxlint' && !ownOnly ? filesToNarrow(plan, pass.environment) : new Set<string>();
  const asksTypes = wanted.size + keyed.size + typeAware.ids.size > 0;
  const types = asksTypes ? typesSource(pass) : undefined;
  const usable = plugin.filter(
    (ruleId) =>
      isOwnRule(ruleId) ||
      !requests.isTypedOnEngine(ruleId) ||
      (types !== undefined && wanted.has(ruleId)),
  );
  return {
    ids: [...new Set([...library, ...usable])].filter((id) => !ownOnly || isOwnRule(id)).sort(),
    testingLibrary,
    types,
    lacksCompiler: types === undefined && [...wanted].some(isOwnRule) && hasProjectConfig(pass),
    typedFiles: filesWith(
      types,
      groups.flatMap((group) => group.files),
    ),
    narrowedFiles: filesWith(types, keyed),
    unfilteredKeys: keyed.size > 0,
    typeAware: types === undefined ? NO_TYPE_AWARE_RULES : typeAware,
  };
}

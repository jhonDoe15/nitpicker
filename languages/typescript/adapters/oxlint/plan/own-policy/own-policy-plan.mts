import type { Environment } from '../../../../../../shared/processes/environment.mts';
import {
  policyPluginsOf,
  ruleIn,
} from '../../../../preset/eslint-config/namespaces/policy-namespaces.mts';
import { policyRequest } from '../../../../preset/eslint-config/shipped/policy-request.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { END_TO_END_ROOT } from '../../../../preset/layout/end-to-end.mts';
import { isUnwrappedRule } from '../../run/replay/decorations/replayed-rules.mts';
import { withReplayDecorations } from '../decorations/group-decorations.mts';
import { type ConfigPlan, shippedPlan } from '../engine-plan.mts';
import { listNativeRules } from '../rule-listing.mts';

/** A lint of the files that globs name in a project. */
export type LintedFiles = {
  readonly root: string;
  readonly patterns: readonly string[];
  readonly environment: Environment;
};

/** A plan with what else a lint has to know: the rules oxlint has itself, and where end-to-end tests are. */
export async function completePlan(
  plan: () => Promise<ConfigPlan>,
  { environment }: LintedFiles,
  { nativeRules = listNativeRules, layout = readLayout } = {},
): Promise<object> {
  const [listed, planned] = await Promise.all([nativeRules(environment), plan()]);
  const endToEnd = layout(environment).isEndToEndTest(`${END_TO_END_ROOT}/`)
    ? { endToEndRoot: END_TO_END_ROOT }
    : {};
  return { ...planned, ...endToEnd, nativeRules: listed };
}

async function groupedByEngine(lint: LintedFiles): Promise<ConfigPlan> {
  const { root, patterns, environment } = lint;
  const plan = await shippedPlan(lint, patterns, await policyRequest(root, environment));
  const ruleIds = plan.groups.flatMap(({ rules }) => Object.keys(rules));
  const plugins = await policyPluginsOf(ruleIds.filter((ruleId) => !isUnwrappedRule(ruleId)));
  function definition(ruleId: string): unknown {
    return ruleIn(plugins, ruleId);
  }
  return { ...plan, groups: plan.groups.map((group) => withReplayDecorations(group, definition)) };
}

/** The plan of a lint by nitpicker's own policy. The engine evaluates that policy, so no config is loaded for it. */
export async function ownPolicyPlan(lint: LintedFiles): Promise<object> {
  return completePlan(() => groupedByEngine(lint), lint);
}

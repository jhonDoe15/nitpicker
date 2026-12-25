import { nativeRuleIndex, PARITY_BRIDGED_RULES, translateRule } from '../oxlint-translation.mts';
import type { OxlintPlan, PlanGroup } from './oxlint-shapes.mts';

export type TypedCoverage = {
  readonly rules: ReadonlySet<string>;
  readonly files: ReadonlySet<string>;
};

export type TypedMode = string | undefined;

export function residualRulesOf(plan: OxlintPlan): (group: PlanGroup) => string[] {
  const typed = new Set(plan.typedPluginRules);
  const context = {
    nativeRules: nativeRuleIndex(plan.nativeRules),
    bridgedRules: PARITY_BRIDGED_RULES,
  };
  return (group) => [
    ...Object.keys(group.rules).filter(
      (ruleId) => typed.has(ruleId) && translateRule(ruleId, context).plugin !== undefined,
    ),
    ...(group.programRules ?? []),
  ];
}

export function typedGroups(
  plan: OxlintPlan,
  mode: TypedMode,
  typed: ReadonlySet<string>,
): PlanGroup[] {
  const residualRules = residualRulesOf(plan);
  return plan.groups.filter((group) => {
    const residual = residualRules(group);
    if (mode === 'off' || !residual.some((ruleId) => typed.has(ruleId))) {
      return false;
    }
    return mode === 'always' || residual.every((ruleId) => typed.has(ruleId));
  });
}

function splitByCoverage(group: PlanGroup, coverage: TypedCoverage): PlanGroup[] {
  const covered = Object.keys(group.rules).filter((ruleId) => coverage.rules.has(ruleId));
  if (covered.length === 0) {
    return [group];
  }
  const outside = group.files.filter((file) => !coverage.files.has(file));
  return [
    { ...group, files: group.files.filter((file) => coverage.files.has(file)) },
    { ...group, files: outside, programRules: [...(group.programRules ?? []), ...covered] },
  ].filter((part) => part.files.length > 0);
}

export function withTypedCoverage(plan: OxlintPlan, coverage: TypedCoverage): OxlintPlan {
  return coverage.rules.size === 0
    ? plan
    : {
        ...plan,
        groups: plan.groups.flatMap((group) => splitByCoverage(group, coverage)),
        typedPluginRules: plan.typedPluginRules.filter((ruleId) => !coverage.rules.has(ruleId)),
      };
}

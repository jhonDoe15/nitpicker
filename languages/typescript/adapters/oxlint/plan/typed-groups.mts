import { nativeRuleIndex, PARITY_BRIDGED_RULES, translateRule } from '../oxlint-translation.mts';
import { isOwnRule } from '../run/replay/decorations/replayed-rules.mts';
import type { OxlintPlan, PlanGroup } from './oxlint-shapes.mts';

export type TypedCoverage = {
  readonly rules: ReadonlySet<string>;
  readonly files: ReadonlySet<string>;
};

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

export function typedGroups(plan: OxlintPlan, typed: ReadonlySet<string>): PlanGroup[] {
  const residualRules = residualRulesOf(plan);
  return plan.groups.filter((group) => {
    const onEngine = residualRules(group).filter((ruleId) => typed.has(ruleId));
    return (
      onEngine.some(isOwnRule) ||
      (onEngine.length > 0 && onEngine.length === residualRules(group).length)
    );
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
  return {
    ...plan,
    groups: plan.groups.flatMap((group) => splitByCoverage(group, coverage)),
    typedPluginRules: plan.typedPluginRules.filter(
      (ruleId) => !(coverage.rules.has(ruleId) || isOwnRule(ruleId)),
    ),
  };
}

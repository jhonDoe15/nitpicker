import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { matchesDependencyRule } from './dependency-matchers.mts';
import {
  type Fields,
  type Patterns,
  type Restriction,
  type Rule,
  extractGroups,
  matchesPath,
  matchesPathNot,
  matchesToPath,
  matchesToPathNot,
  ownsKey,
  restrictionOf,
} from './rule-patterns.mts';

export type RuleSet = Fields & {
  forbidden?: unknown;
  readonly allowed?: unknown;
  readonly required?: unknown;
  readonly allowedSeverity?: unknown;
};

type Found = { readonly severity: unknown; readonly name: unknown };

type Matcher = {
  readonly isInteresting: (rule: Rule) => boolean;
  readonly match: (rule: Rule) => boolean;
};

type Check = { readonly patterns: Patterns; readonly rule: Rule; readonly module: unknown };

const SEVERITY_ORDER: Readonly<Record<string, number>> = { error: 1, warn: 2, info: 3 };
const LESS_THAN = 'numberOfDependentsLessThan';
const MORE_THAN = 'numberOfDependentsMoreThan';
const ORPHAN = 'orphan';
const REACHABLE = 'reachable';
const MODULE = 'module';
const SOURCE = 'source';

function isModuleOnlyRule(rule: unknown): boolean {
  return (
    ownsKey(fieldOf(rule, 'from'), ORPHAN) ||
    ownsKey(fieldOf(rule, 'to'), REACHABLE) ||
    ownsKey(rule, MODULE)
  );
}

function isFolderScope(rule: unknown): boolean {
  return (fieldOf(rule, 'scope') ?? MODULE) === 'folder';
}

function isRule(value: unknown): value is Rule {
  return typeof value === 'object' && value !== null;
}

export function rulesOf(value: unknown): Rule[] {
  return listOf(value).filter(isRule);
}

function toPathMatches({ patterns, rule }: Check, text: unknown, groups: readonly string[]) {
  return (
    matchesToPath(patterns, rule, { text, groups }) &&
    matchesToPathNot(patterns, rule, { text, groups })
  );
}

function sourceMatches(patterns: Patterns, restriction: Restriction, text: unknown): boolean {
  return matchesPath(patterns, restriction, text) && matchesPathNot(patterns, restriction, text);
}

function matchesOrphanRule({ patterns, rule, module }: Check): boolean {
  const from = fieldOf(rule, 'from');

  return (
    ownsKey(from, ORPHAN) &&
    fieldOf(module, ORPHAN) === fieldOf(from, ORPHAN) &&
    sourceMatches(patterns, restrictionOf(rule, 'from'), fieldOf(module, SOURCE))
  );
}

function matchesReachableRule(check: Check): boolean {
  const { patterns, rule, module } = check;

  if (!(ownsKey(rule.to, REACHABLE) && ownsKey(module, REACHABLE))) {
    return false;
  }

  const record = listOf(fieldOf(module, REACHABLE)).find(
    (reachable) =>
      fieldOf(reachable, 'asDefinedInRule') === rule['name'] &&
      fieldOf(reachable, 'value') === fieldOf(rule.to, REACHABLE),
  );

  return (
    record !== undefined &&
    toPathMatches(
      check,
      fieldOf(module, SOURCE),
      extractGroups(patterns, restrictionOf(rule, 'from'), fieldOf(record, 'matchedFrom')),
    )
  );
}

function matchesReachesRule(check: Check): boolean {
  const { rule, module } = check;

  return (
    ownsKey(rule.to, REACHABLE) &&
    ownsKey(module, 'reaches') &&
    listOf(fieldOf(module, 'reaches')).some(
      (reaches) =>
        fieldOf(reaches, 'asDefinedInRule') === rule['name'] &&
        listOf(fieldOf(reaches, 'modules')).some((target) =>
          toPathMatches(check, fieldOf(target, SOURCE), []),
        ),
    )
  );
}

function dependentsCountMatches({ patterns, rule }: Check, dependents: unknown): boolean {
  if (!Array.isArray(dependents)) {
    throw new TypeError('Cannot count the dependents of a module without dependents');
  }

  const count = dependents.filter((dependent) =>
    sourceMatches(patterns, restrictionOf(rule, 'from'), dependent),
  ).length;
  const less = fieldOf(rule.module, LESS_THAN);
  const more = fieldOf(rule.module, MORE_THAN);

  return (!less || count < Number(less)) && (!more || count > Number(more));
}

function matchesDependentsRule(check: Check): boolean {
  const { patterns, rule, module } = check;

  if (!(
    (ownsKey(module, 'dependents') && ownsKey(rule.module, LESS_THAN)) ||
    ownsKey(rule.module, MORE_THAN)
  )) {
    return false;
  }

  return (
    sourceMatches(patterns, restrictionOf(rule, MODULE), fieldOf(module, SOURCE)) &&
    dependentsCountMatches(check, fieldOf(module, 'dependents'))
  );
}

function reachesNothingRequired(check: Check): boolean {
  const { patterns, rule, module } = check;
  const groups = extractGroups(patterns, restrictionOf(rule, MODULE), fieldOf(module, SOURCE));

  return !(
    matchesToPath(patterns, rule, { text: fieldOf(module, SOURCE), groups }) ||
    listOf(fieldOf(module, 'dependencies')).some((dependency) =>
      matchesToPath(patterns, rule, { text: fieldOf(dependency, 'resolved'), groups }),
    )
  );
}

function violatesRequiredRule(check: Check): boolean {
  const { patterns, rule, module } = check;

  if (!sourceMatches(patterns, restrictionOf(rule, MODULE), fieldOf(module, SOURCE))) {
    return false;
  }

  const reachable = fieldOf(rule.to, REACHABLE);

  return !(reachable && matchesReachesRule(check)) && reachesNothingRequired(check);
}

function compareSeverity(first: Found, second: Found): number {
  return (
    (SEVERITY_ORDER[String(first.severity)] ?? Number.NaN) -
    (SEVERITY_ORDER[String(second.severity)] ?? Number.NaN)
  );
}

function found(rule: Rule): Found {
  return { severity: rule['severity'], name: rule['name'] };
}

function allowedViolations(ruleSet: RuleSet, matcher: Matcher): Found[] {
  if (!ruleSet.allowed) {
    return [];
  }

  const interesting = rulesOf(ruleSet.allowed).filter(matcher.isInteresting);

  return interesting.length > 0 && !interesting.some(matcher.match)
    ? [{ severity: ruleSet.allowedSeverity, name: 'not-in-allowed' }]
    : [];
}

function validateAgainstRules(
  { patterns, ruleSet }: { readonly patterns: Patterns; readonly ruleSet: RuleSet },
  module: unknown,
  matcher: Matcher,
): Fields {
  const allowed = allowedViolations(ruleSet, matcher);

  ruleSet.forbidden ||= [];
  const forbidden = rulesOf(ruleSet.forbidden).filter(matcher.isInteresting).filter(matcher.match);
  const required = ruleSet.required
    ? rulesOf(ruleSet.required)
        .filter(matcher.isInteresting)
        .filter((rule) => violatesRequiredRule({ patterns, rule, module }))
    : [];
  const violations = allowed.concat(forbidden.map(found), required.map(found));

  violations.sort(compareSeverity);

  return violations.length === 0 ? { valid: true } : { valid: false, rules: violations };
}

export function validateModule(patterns: Patterns, ruleSet: RuleSet, module: unknown): Fields {
  return validateAgainstRules({ patterns, ruleSet }, module, {
    isInteresting: (rule) => isModuleOnlyRule(rule) && !isFolderScope(rule),
    match: (rule) =>
      matchesOrphanRule({ patterns, rule, module }) ||
      matchesReachableRule({ patterns, rule, module }) ||
      matchesReachesRule({ patterns, rule, module }) ||
      matchesDependentsRule({ patterns, rule, module }),
  });
}

export function validateDependency(
  patterns: Patterns,
  ruleSet: RuleSet,
  { from, to }: { readonly from: unknown; readonly to: unknown },
): Fields {
  return validateAgainstRules({ patterns, ruleSet }, from, {
    isInteresting: (rule) => !(isModuleOnlyRule(rule) || isFolderScope(rule)),
    match: (rule) => matchesDependencyRule(patterns, rule, { from, to }),
  });
}

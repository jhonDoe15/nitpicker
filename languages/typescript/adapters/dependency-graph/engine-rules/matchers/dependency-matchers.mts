import path from 'node:path/posix';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import {
  type Patterns,
  type Restriction,
  type Rule,
  extractGroups,
  matchesPath,
  matchesPathNot,
  matchesToPath,
  matchesToPathNot,
  replaceGroupPlaceholders,
  restrictionOf,
} from './rule-patterns.mts';

const DUPLICATES_THAT_MATTER = new Set<unknown>([
  'core',
  'local',
  'localmodule',
  'npm',
  'npm-bundled',
  'npm-dev',
  'npm-no-pkg',
  'npm-optional',
  'npm-peer',
  'npm-unknown',
]);

const EQUAL_PROPERTIES = [
  'preCompilationOnly',
  'couldNotResolve',
  'circular',
  'dynamic',
  'exoticallyRequired',
];

type Target = { readonly text: unknown; readonly groups: readonly string[] };

type Pair = {
  readonly from: unknown;
  readonly to: unknown;
  readonly source?: SourceMatch;
};

type ViaTest = {
  readonly patterns: Patterns;
  readonly groups: readonly string[];
  readonly cycle: readonly unknown[];
};

type Match = {
  readonly patterns: Patterns;
  readonly to: Restriction;
  readonly module: unknown;
  readonly dependency: unknown;
  readonly groups: readonly string[];
};

type PropertyTest = readonly [ruleProperty: string, property: string, negated: boolean];

const DEPENDENCY_TYPES = 'dependencyTypes';
const SOURCE = 'source';
const LICENSE = 'license';
const EXOTIC_REQUIRE = 'exoticRequire';
const PROPERTY_TESTS: readonly PropertyTest[] = [
  [LICENSE, LICENSE, false],
  ['licenseNot', LICENSE, true],
  [EXOTIC_REQUIRE, EXOTIC_REQUIRE, false],
  ['exoticRequireNot', EXOTIC_REQUIRE, true],
];

function intersects(left: readonly unknown[], right: readonly unknown[]): boolean {
  if (left.length === 0 || right.length === 0) {
    return false;
  }

  return right.length < left.length
    ? right.some((item) => left.includes(item))
    : left.some((item) => right.includes(item));
}

function typesOf(value: unknown): readonly unknown[] {
  return listOf(fieldOf(value, DEPENDENCY_TYPES));
}

function propertyEquals(to: Restriction, dependency: unknown, property: string): boolean {
  return !Object.hasOwn(to, property) || fieldOf(dependency, property) === to[property];
}

function propertyMatches(
  { patterns, to, dependency }: Match,
  [ruleProperty, property, negated]: PropertyTest,
): boolean {
  const value = fieldOf(dependency, property);

  return (
    !to[ruleProperty] ||
    (Boolean(value) && patterns.regExp(to[ruleProperty]).test(String(value)) !== negated)
  );
}

function typesMatch(step: unknown, wanted: unknown): boolean {
  return listOf(wanted).some((type) => typesOf(step).includes(type));
}

function cycleTest(cycle: readonly unknown[], all: boolean) {
  return (test: (step: unknown) => boolean): boolean =>
    all ? cycle.every(test) : cycle.some(test);
}

function viaMatches(via: unknown, { patterns, groups, cycle }: ViaTest, only: boolean): boolean {
  function nameMatches(pattern: unknown): (step: unknown) => boolean {
    return (step) =>
      patterns
        .regExp(replaceGroupPlaceholders(pattern, groups))
        .test(String(fieldOf(step, 'name')));
  }
  const any = cycleTest(cycle, only);
  const all = cycleTest(cycle, !only);
  let result = true;

  if (fieldOf(via, 'path')) {
    result = any(nameMatches(fieldOf(via, 'path')));
  }
  if (fieldOf(via, 'pathNot')) {
    result = !all(nameMatches(fieldOf(via, 'pathNot')));
  }
  if (fieldOf(via, DEPENDENCY_TYPES)) {
    result &&= any((step) => typesMatch(step, fieldOf(via, DEPENDENCY_TYPES)));
  }
  if (fieldOf(via, 'dependencyTypesNot')) {
    result &&= !all((step) => typesMatch(step, fieldOf(via, 'dependencyTypesNot')));
  }

  return result;
}

function viasMatch({ patterns, to, dependency, groups }: Match): boolean {
  const cycle = fieldOf(dependency, 'cycle');

  if (!cycle) {
    return true;
  }

  const test = { patterns, groups, cycle: listOf(cycle) };

  return (
    (!to['via'] || viaMatches(to['via'], test, false)) &&
    (!to['viaOnly'] || viaMatches(to['viaOnly'], test, true))
  );
}

function moreUnstableMatches({ to, module, dependency }: Match): boolean {
  if (!Object.hasOwn(to, 'moreUnstable')) {
    return true;
  }

  const fromValue = fieldOf(module, 'instability');
  const toValue = fieldOf(dependency, 'instability');

  if (typeof fromValue !== 'number' || typeof toValue !== 'number') {
    return false;
  }

  return to['moreUnstable'] ? fromValue < toValue : fromValue >= toValue;
}

function typeCountMatches({ to, dependency }: Match): boolean {
  return (
    !Object.hasOwn(to, 'moreThanOneDependencyType') ||
    to['moreThanOneDependencyType'] ===
      typesOf(dependency).filter((type) => DUPLICATES_THAT_MATTER.has(type)).length > 1
  );
}

function ancestorMatches({ to, module, dependency }: Match): boolean {
  if (!Object.hasOwn(to, 'ancestor')) {
    return true;
  }
  if (fieldOf(dependency, 'coreModule') || fieldOf(dependency, 'couldNotResolve')) {
    return false;
  }

  const modulePath = path.dirname(path.resolve(String(fieldOf(module, SOURCE)))) + path.sep;
  const dependencyPath =
    path.dirname(path.resolve(String(fieldOf(dependency, 'resolved')))) + path.sep;
  const isAncestor =
    modulePath.startsWith(dependencyPath) && modulePath.length > dependencyPath.length;

  return to['ancestor'] ? isAncestor : !isAncestor;
}

function dependencyTypesMatch({ to, dependency }: Match): boolean {
  const types = typesOf(dependency);

  return (
    (!to[DEPENDENCY_TYPES] || intersects(types, listOf(to[DEPENDENCY_TYPES]))) &&
    !(to['dependencyTypesNot'] && intersects(types, listOf(to['dependencyTypesNot'])))
  );
}

function sourcePathsMatch(patterns: Patterns, from: Restriction, source: unknown): boolean {
  return matchesPath(patterns, from, source) && matchesPathNot(patterns, from, source);
}

function targetPathsMatch(patterns: Patterns, rule: Rule, target: Target): boolean {
  return matchesToPath(patterns, rule, target) && matchesToPathNot(patterns, rule, target);
}

function propertiesMatch(match: Match): boolean {
  return (
    EQUAL_PROPERTIES.every((property) => propertyEquals(match.to, match.dependency, property)) &&
    PROPERTY_TESTS.every((test) => propertyMatches(match, test))
  );
}

type SourceMatch = { readonly matches: boolean; readonly groups: readonly string[] };

export function sourceMatchOf(patterns: Patterns, rule: Rule, module: unknown): SourceMatch {
  const from = restrictionOf(rule, 'from');
  const source = fieldOf(module, SOURCE);

  return {
    matches: sourcePathsMatch(patterns, from, source),
    groups: extractGroups(patterns, from, source),
  };
}

export function matchesDependencyRule(
  patterns: Patterns,
  rule: Rule,
  { from, to, source = sourceMatchOf(patterns, rule, from) }: Pair,
): boolean {
  const { matches, groups } = source;
  const match: Match = {
    patterns,
    to: restrictionOf(rule, 'to'),
    module: from,
    dependency: to,
    groups,
  };

  return (
    matches &&
    targetPathsMatch(patterns, rule, { text: fieldOf(to, 'resolved'), groups }) &&
    dependencyTypesMatch(match) &&
    typeCountMatches(match) &&
    propertiesMatch(match) &&
    viasMatch(match) &&
    moreUnstableMatches(match) &&
    ancestorMatches(match)
  );
}

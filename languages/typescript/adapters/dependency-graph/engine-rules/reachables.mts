import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { GraphIndex, Step } from './graph-index.mts';
import {
  type Fields,
  type Patterns,
  type Rule,
  extractGroups,
  matchesPath,
  matchesPathNot,
  matchesToPath,
  matchesToPathNot,
  restrictionOf,
} from './matchers/rule-patterns.mts';
import { type RuleSet, rulesOf } from './matchers/validations.mts';

type Reachable = {
  value: boolean;
  readonly asDefinedInRule: unknown;
  readonly matchedFrom: unknown;
};

type Reaches = { readonly asDefinedInRule: unknown; modules: { source: unknown; via: Step[] }[] };

type Records = {
  readonly reaches: Map<Fields, Reaches[]>;
  readonly reachable: Map<Fields, Reachable[]>;
};

type Analysis = {
  readonly patterns: Patterns;
  readonly index: GraphIndex;
  readonly graph: readonly Fields[];
  readonly rule: Rule;
  readonly records: Records;
};

type Found = { readonly from: Fields; readonly to: Fields; readonly path: Step[] };

const CAPTURING_GROUP = /\$[0-9]+/;
const NOT_IN_ALLOWED = 'not-in-allowed';
const REACHABLE = 'reachable';
const SOURCE = 'source';

function isReachableRule(rule: Rule): boolean {
  return Object.hasOwn(rule.to ?? {}, REACHABLE);
}

function inRuleFrom(patterns: Patterns, rule: Rule): (module: Fields) => boolean {
  const restriction = rule.from ?? rule.module;

  if (!restriction) {
    return () => false;
  }

  return (module) =>
    matchesPath(patterns, restriction, module[SOURCE]) &&
    matchesPathNot(patterns, restriction, module[SOURCE]);
}

function inRuleTo({ patterns, rule }: Analysis, target: Fields, from: Fields | undefined): boolean {
  const groups =
    from === undefined ? [] : extractGroups(patterns, rule.from ?? rule.module, from[SOURCE]);
  const text = target[SOURCE];

  return (
    matchesToPath(patterns, rule, { text, groups }) &&
    matchesToPathNot(patterns, rule, { text, groups })
  );
}

function hasCapturingGroups(rule: Rule): boolean {
  return [fieldOf(rule.to, 'path'), fieldOf(rule.to, 'pathNot')].some(
    (pattern) =>
      (typeof pattern === 'string' && CAPTURING_GROUP.test(pattern)) ||
      (pattern instanceof RegExp && CAPTURING_GROUP.test(pattern.source)),
  );
}

function recordReaches({ rule, records }: Analysis, { from, to, path }: Found): void {
  const reaches = records.reaches.get(from) ?? [];
  const existing = reaches.find(({ asDefinedInRule }) => asDefinedInRule === rule['name']);
  const entry = { source: to[SOURCE], via: path };

  if (existing === undefined) {
    reaches.push({ asDefinedInRule: rule['name'], modules: [entry] });
  } else {
    existing.modules = existing.modules.concat(entry);
  }
  records.reaches.set(from, reaches);
  from['reaches'] = reaches;
}

function recordReachable({ rule, records }: Analysis, { from, to, path }: Found): void {
  const reachables = records.reachable.get(to) ?? [];
  const existing = reachables.find(({ asDefinedInRule }) => asDefinedInRule === rule['name']);

  if (existing === undefined) {
    reachables.push({
      value: path.length > 0,
      asDefinedInRule: rule['name'],
      matchedFrom: from[SOURCE],
    });
  } else {
    existing.value ||= path.length > 0;
  }
  records.reachable.set(to, reachables);
  to[REACHABLE] = reachables;
}

function addReaches(analysis: Analysis, from: Fields): void {
  const targets = analysis.graph.filter(
    (to) => from[SOURCE] !== to[SOURCE] && inRuleTo(analysis, to, from),
  );

  for (const to of targets) {
    const path = analysis.index.getPath(from[SOURCE], to[SOURCE]);

    if (path.length > 0) {
      recordReaches(analysis, { from, to, path });
    }
  }
}

function addReachable(analysis: Analysis, to: Fields, fromModules: readonly Fields[]): void {
  let found = false;

  for (const from of fromModules) {
    if (!found && to[SOURCE] !== from[SOURCE] && inRuleTo(analysis, to, from)) {
      const path = analysis.index.getPath(from[SOURCE], to[SOURCE]);

      found = path.length > 0;
      recordReachable(analysis, { from, to, path });
    }
  }
}

function shouldAddReachable(analysis: Analysis, module: Fields, fromModules: readonly Fields[]) {
  const { rule } = analysis;

  if (fieldOf(rule.to, REACHABLE) !== false && rule['name'] !== NOT_IN_ALLOWED && !rule.module) {
    return false;
  }

  return hasCapturingGroups(rule)
    ? fromModules.some((from) => inRuleTo(analysis, module, from))
    : inRuleTo(analysis, module, undefined);
}

function addReachability(analysis: Analysis): void {
  const { patterns, rule, graph } = analysis;
  const isFrom = inRuleFrom(patterns, rule);
  const fromModules = graph.filter(isFrom);
  const addsReaches =
    fieldOf(restrictionOf(rule, 'to'), REACHABLE) === true || rule['name'] === NOT_IN_ALLOWED;

  for (const module of graph) {
    if (addsReaches && isFrom(module)) {
      addReaches(analysis, module);
    }
    if (shouldAddReachable(analysis, module, fromModules)) {
      addReachable(analysis, module, fromModules);
    }
  }
}

export function deriveReachables(
  { patterns, index }: Pick<Analysis, 'patterns' | 'index'>,
  modules: readonly Fields[],
  ruleSet: RuleSet | undefined,
): Fields[] {
  const rules = [
    ...rulesOf(ruleSet?.forbidden),
    ...rulesOf(ruleSet?.allowed),
    ...rulesOf(ruleSet?.required),
  ].filter(isReachableRule);
  const graph = modules.map((module) => ({ ...module }));
  const records: Records = { reaches: new Map(), reachable: new Map() };

  for (const rule of rules) {
    addReachability({ patterns, index, graph, rule, records });
  }

  return graph;
}

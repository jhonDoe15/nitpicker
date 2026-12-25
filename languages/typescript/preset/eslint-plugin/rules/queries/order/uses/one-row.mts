import type { TSESTree } from '@typescript-eslint/utils';
import { matches } from '../../../lifecycles/shared/scopes.mts';
import type { Context } from '../../../security/security-values.mts';
import type { Step } from '../../query-chains.mts';
import { holdsInEachBranch, type PickBranch } from './keys/branches.mts';
import {
  columnKey,
  columnOf,
  NULL,
  ownColumn,
  NONE_OF,
  NOT_NULL,
  VALUE,
  valueFact,
  type Fact,
  type Tables,
} from './keys/column-facts.mts';
import { ID_KEY, uniqueKeys, type UniqueKey } from './keys/drizzle-keys.mts';
import { comparisonFacts, conditionFacts } from './keys/filter-facts.mts';
import { tablesIn } from './keys/helper-filters.mts';
import type { RelationKeys } from '../relations/prisma-relations.mts';
import { queriedNode, tableLabel } from './table-names.mts';

type MaybeNode = TSESTree.Node | undefined;
type Source = {
  readonly label: string | undefined;
  readonly node: MaybeNode;
  readonly join?: Step;
};
type Chain = { readonly steps: readonly Step[]; readonly root: TSESTree.Node | undefined };

const WHERE_STEPS = new Set<string | undefined>(['where', 'andWhere']);
const INNER_JOINS = new Set<string | undefined>(['join', 'innerJoin']);
const JOIN_STEP = /join/iu;
const OUTER_JOIN = /^(?:right|full)/iu;
const ALTERNATIVE_STEP = /^(?:or(?!der)|union|intersect|except)/u;

type Query = {
  readonly context: Context;
  readonly steps: readonly Step[];
  readonly grouped: readonly Step[];
  readonly pick: PickBranch;
};

function tablesOf(
  { context, pick }: Pick<Query, 'context' | 'pick'>,
  wanted: string | undefined,
  known: readonly (string | undefined)[],
): Tables {
  return { ...tablesIn(context, new Map()), depth: 0, pick, wanted, known };
}

function isCertainText(condition: Fact, { kind, texts }: Fact): boolean {
  if (condition.kind !== NONE_OF) {
    return kind !== NONE_OF && texts.every((text) => condition.texts.includes(text));
  }
  return kind === NONE_OF
    ? condition.texts.every((text) => texts.includes(text))
    : !texts.some((text) => condition.texts.includes(text));
}

function isCertain(condition: Fact, fact: Fact): boolean {
  if (fact.column !== condition.column) {
    return false;
  }
  if (condition.kind === NULL || fact.kind === NULL) {
    return condition.kind === fact.kind;
  }
  const isKnown = condition.texts.length > 0 && fact.texts.length > 0;
  return condition.kind === NOT_NULL || (isKnown && isCertainText(condition, fact));
}

function isFixedBy(facts: readonly Fact[]): (key: UniqueKey) => boolean {
  const isFixed = (key: UniqueKey, name: string): boolean =>
    facts.some(
      ({ column, kind }) =>
        column === name && (kind === VALUE || (kind === NULL && key.hasOneNull === true)),
    );
  return (key) =>
    key.columns.every((column) => isFixed(key, column)) &&
    key.only.every((condition) => facts.some((fact) => isCertain(condition, fact)));
}

function fixesRow(context: Context, table: MaybeNode, facts: readonly Fact[]): boolean {
  return facts.length > 0 && uniqueKeys(context, table).some(isFixedBy(facts));
}

function whereFacts(tables: Tables, { call }: Step): readonly Fact[] {
  const [column, value] = call.arguments;
  if (call.arguments.length === 2 && columnOf(tables, column) !== undefined) {
    return valueFact(tables, column, value);
  }
  const compared = comparisonFacts(tables, call.arguments);
  return compared.length > 0 ? compared : conditionFacts(tables, column).facts;
}

function columnFacts(tables: Tables, condition: TSESTree.Node): Fact[] {
  const isQualified = columnOf(tables, condition)?.owner !== undefined;
  const column = isQualified ? ownColumn(tables, condition) : undefined;
  return column === undefined ? [] : [{ column, kind: VALUE, texts: [] }];
}

function stepFacts(tables: Tables, step: Step, { join }: Source): readonly Fact[] {
  if (WHERE_STEPS.has(step.name)) {
    return whereFacts(tables, step);
  }
  const isOwn = step === join;
  const conditions = isOwn || INNER_JOINS.has(step.name) ? step.call.arguments.slice(1) : [];
  return conditions.flatMap((condition) =>
    isOwn && columnOf(tables, condition) !== undefined
      ? columnFacts(tables, condition)
      : conditionFacts(tables, condition).facts,
  );
}

function certainSteps(steps: readonly Step[]): readonly Step[] {
  const isOuter = steps.some(({ name }) => matches(OUTER_JOIN, name));
  return isOuter ? steps.filter(({ name }) => WHERE_STEPS.has(name)) : steps;
}

function sourceFacts(query: Query, source: Source, open: readonly Source[]): readonly Fact[] {
  const tables = tablesOf(
    query,
    source.label,
    open.map(({ label }) => label),
  );
  return query.steps.flatMap((step) => stepFacts(tables, step, source));
}

function openSources(query: Query, sources: readonly Source[]): readonly Source[] {
  const rounds = [sources];
  for (const open of rounds) {
    const fixed = open.find((source) =>
      fixesRow(query.context, source.node, sourceFacts(query, source, open)),
    );
    if (fixed === undefined) {
      return open;
    }
    rounds.push(open.filter((source) => source !== fixed));
  }
  return [];
}

function joinSource(context: Context, join: Step): Source {
  const [node] = join.call.arguments;
  return { label: tableLabel(context, node), node, join };
}

function isSettled(query: Query, sources: readonly Source[]): (node: TSESTree.Node) => boolean {
  const open = openSources(query, sources);
  return (node: TSESTree.Node): boolean => {
    const { owner, name } = columnOf(tablesOf(query, undefined, []), node) ?? {};
    const source = sources.find(({ label }) => label !== undefined && label === owner);
    if (source === undefined || name === undefined) {
      return false;
    }
    return (
      !open.includes(source) ||
      sourceFacts(query, source, open).some(
        ({ kind, column }) => kind === VALUE && column === columnKey(name),
      )
    );
  };
}

function givesOneGroup(query: Query, sources: readonly Source[]): boolean {
  const groups = query.grouped.flatMap(({ call }) => call.arguments);
  const steps = query.steps.filter(({ name }) => WHERE_STEPS.has(name) || INNER_JOINS.has(name));
  return groups.length > 0 && groups.every(isSettled({ ...query, steps }, sources));
}

function givesOneRow(query: Query, sources: readonly Source[]): boolean {
  return openSources(query, sources).length === 0 || givesOneGroup(query, sources);
}

export function chainFixesRow(context: Context, { steps, root }: Chain): boolean {
  const node = queriedNode(steps, root);
  const queried = { label: tableLabel(context, node), node };
  const takesEntities = steps.some(({ name }) => name === 'take');
  const joins = steps
    .filter(({ name }) => !takesEntities && matches(JOIN_STEP, name))
    .map((join) => joinSource(context, join));
  const grouped = steps.filter(({ name }) => name === 'groupBy');
  const certain = certainSteps(steps);
  return (
    !steps.some(({ name }) => matches(ALTERNATIVE_STEP, name)) &&
    joins.every(({ label }) => label !== undefined) &&
    holdsInEachBranch((pick) =>
      givesOneRow({ context, steps: certain, grouped, pick }, [queried, ...joins]),
    )
  );
}

export function optionsFixRow(
  context: Context,
  where: MaybeNode,
  { fixed, keys }: RelationKeys = { fixed: [], keys: [ID_KEY.columns] },
): boolean {
  const given = fixed.map((name): Fact => ({ column: columnKey(name), kind: VALUE, texts: [] }));
  const named = keys.map((key) => ({ ...ID_KEY, columns: key.map(columnKey) }));
  return holdsInEachBranch((pick) => {
    const { facts } = conditionFacts(tablesOf({ context, pick }, undefined, []), where);
    return named.some(isFixedBy([...given, ...facts]));
  });
}

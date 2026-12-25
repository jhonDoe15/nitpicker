import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode, stringValue } from '../../../../analysis/constant-resolution.mts';
import { valueAt, type Place } from '../../../../analysis/imported/source-modules.mts';
import {
  callName,
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../../security/security-values.mts';
import { nameOf } from '../../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../../shared/traversal.mts';
import { soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { tablePlace } from '../table-names.mts';
import { columnKey, type Fact, type Tables } from './column-facts.mts';
import { conditionFacts } from './filter-facts.mts';

type MaybeNode = TSESTree.Node | undefined;
export type UniqueKey = {
  readonly columns: readonly string[];
  readonly only: readonly Fact[];
  readonly hasOneNull?: true;
  readonly isPrimary: boolean;
};
type Named = { readonly name: string | undefined; readonly call: TSESTree.CallExpression };

export const ID_KEY: UniqueKey = { columns: ['id'], only: [], isPrimary: false };
const PRIMARY_KEY = 'primaryKey';
const UNIQUE_COLUMN = new Set<string | undefined>([PRIMARY_KEY, 'unique']);
const UNIQUE_BUILDERS = new Set<string | undefined>(['uniqueIndex', 'unique']);
const ALIASES = new Set<string | undefined>(['alias', 'aliasedTable']);
const DECLARED: Tables = {
  module: undefined,
  passed: new Map(),
  depth: 0,
  pick: () => undefined,
  taken: () => undefined,
  labelOf: () => '',
  called: () => undefined,
  resolve: (node) => node,
  wanted: undefined,
  known: [],
};

function calledOn(node: TSESTree.Node): MaybeNode {
  return node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression
    ? node.callee.object
    : undefined;
}

function chained(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf<TSESTree.Node>(unwrapped(node), calledOn);
}

function callsOf(node: TSESTree.Node): Named[] {
  return chained(node)
    .filter((link) => link.type === AST_NODE_TYPES.CallExpression)
    .map((call) => ({ name: callName(call), call }));
}

function columnName(node: TSESTree.Node): string | undefined {
  const column = chained(node).at(-1);
  const name =
    column?.type === AST_NODE_TYPES.MemberExpression ? memberName(column) : nameOf(column);
  return name === undefined ? undefined : columnKey(name);
}

function keyOf(nodes: readonly TSESTree.Node[], only: readonly Fact[] = []): UniqueKey[] {
  const columns = nodes.map(columnName).filter((name) => name !== undefined);
  return columns.length === nodes.length && columns.length > 0
    ? [{ columns, only, isPrimary: false }]
    : [];
}

function objectAt(node: MaybeNode): TSESTree.Property[] {
  const target = unwrapped(node);
  const value = isFunctionNode(target) ? unwrapped(soleReturnedValue(target)) : target;
  return value?.type === AST_NODE_TYPES.ObjectExpression
    ? value.properties.filter((property) => property.type === AST_NODE_TYPES.Property)
    : [];
}

function listAt(node: MaybeNode): TSESTree.Node[] {
  const target = unwrapped(node);
  const value = isFunctionNode(target) ? unwrapped(soleReturnedValue(target)) : target;
  return value?.type === AST_NODE_TYPES.ArrayExpression
    ? value.elements.filter((element) => element !== null)
    : [];
}

function columnKeys(columns: MaybeNode): UniqueKey[] {
  return objectAt(columns).flatMap((property) => {
    const name = staticKey(property);
    const calls = callsOf(property.value).map((call) => call.name);
    return name !== undefined && calls.some((call) => UNIQUE_COLUMN.has(call))
      ? [{ columns: [columnKey(name)], only: [], isPrimary: calls.includes(PRIMARY_KEY) }]
      : [];
  });
}

function primaryKey({ arguments: args }: TSESTree.CallExpression): UniqueKey[] {
  const listed = objectAt(args[0]).find((property) => staticKey(property) === 'columns');
  const [key] = keyOf(listed === undefined ? args : listAt(listed.value));
  return key === undefined ? [] : [{ ...key, isPrimary: true }];
}

function argumentsOf(calls: readonly Named[], wanted: string): TSESTree.Node[] {
  return calls.find(({ name }) => name === wanted)?.call.arguments ?? [];
}

function uniqueKey(calls: readonly Named[]): UniqueKey[] {
  const on = argumentsOf(calls, 'on');
  const { facts, isWhole } = conditionFacts(DECLARED, argumentsOf(calls, 'where')[0]);
  const keys = keyOf(on.length > 0 ? on : argumentsOf(calls, 'using').slice(1), facts);
  const isOneNull = calls.some(({ name }) => name === 'nullsNotDistinct');
  return isWhole ? keys.map((key) => (isOneNull ? { ...key, hasOneNull: true } : key)) : [];
}

function entryKeys(entry: TSESTree.Node): UniqueKey[] {
  const calls = callsOf(entry);
  const builder = calls.at(-1);
  if (builder?.name === PRIMARY_KEY) {
    return primaryKey(builder.call);
  }
  return UNIQUE_BUILDERS.has(builder?.name) ? uniqueKey(calls) : [];
}

function declaredKeys(table: TSESTree.CallExpression): UniqueKey[] {
  const [name, columns, config] = table.arguments;
  if (stringValue(name) === undefined) {
    return [];
  }
  const entries = [...listAt(config), ...objectAt(config).map(({ value }) => value)];
  return [...columnKeys(columns), ...entries.flatMap(entryKeys)];
}

function calledAt(place: Place | undefined): TSESTree.CallExpression | undefined {
  const made = unwrapped(place?.node);
  return made?.type === AST_NODE_TYPES.CallExpression ? made : undefined;
}

function aliasedTable(context: Context, { module, node }: Place): MaybeNode {
  const made = unwrapped(node);
  return module.filename === context.filename &&
    made.type === AST_NODE_TYPES.CallExpression &&
    ALIASES.has(callName(made))
    ? unwrapped(made.arguments[0])
    : undefined;
}

export function uniqueKeys(context: Context, table: MaybeNode): UniqueKey[] {
  const target = unwrapped(table);
  const named = target && tablePlace(context, target);
  const place = named && valueAt(named.module, named.node);
  const aliased = place && aliasedTable(context, place);
  const declared = calledAt(aliased === undefined ? place : valueAt(context, aliased));
  const keys = declared === undefined ? [] : declaredKeys(declared);
  return keys.some(({ isPrimary }) => isPrimary) ? keys : [ID_KEY, ...keys];
}

import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import { memberName, staticKey, type Context } from '../../security/security-values.mts';
import { chainOf, identifierName } from '../../typed/node-views.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { descendants, skipped } from '../io-origin.mts';
import { calledName, explicitSize, resolvedValue } from './fixed-collections.mts';

type MaybeNode = TSESTree.Node | undefined;

const wordsOf: (name: string) => string[] = untypedWordsOf;
const { DefinitionType } = TSESLint.Scope;
const PAGE_KEYS = new Set<string | undefined>(['take', 'limit']);
const ROWS = new Set<string | undefined>([
  'rows',
  'data',
  'items',
  'results',
  'records',
  'docs',
  'documents',
]);
const GROWS = new Set<string | undefined>(['flatMap', 'flat', 'concat']);
const NO_LIMIT = new Set<string | undefined>(['undefined', 'Infinity', 'MAX_SAFE_INTEGER']);

function isCountOfRows(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression && wordsOf(calledName(node) ?? '').includes('count')
  );
}

function growsWithRows(value: TSESTree.Node): boolean {
  const capped = value.type === AST_NODE_TYPES.CallExpression && calledName(value) === 'min';
  return !capped && (!explicitSize(value) || [...descendants(value)].some(isCountOfRows));
}

function limitsRows(context: Context, node: MaybeNode): boolean {
  const value = resolvedValue(context, node);
  if (value === undefined || growsWithRows(value)) {
    return false;
  }
  if (value.type === AST_NODE_TYPES.Literal) {
    return typeof value.value === 'number' && value.value > 0;
  }
  const name =
    value.type === AST_NODE_TYPES.MemberExpression ? memberName(value) : identifierName(value);
  return !NO_LIMIT.has(name) && value.type !== AST_NODE_TYPES.UnaryExpression;
}

function pageOption(context: Context, argument: TSESTree.Node): boolean {
  const options = resolvedValue(context, argument);
  return (
    options?.type === AST_NODE_TYPES.ObjectExpression &&
    options.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        PAGE_KEYS.has(staticKey(property)) &&
        limitsRows(context, property.value),
    )
  );
}

function asCall(node: MaybeNode): TSESTree.CallExpression | undefined {
  const target =
    node?.type === AST_NODE_TYPES.ChainExpression ||
    node?.type === AST_NODE_TYPES.TSNonNullExpression
      ? node.expression
      : node;
  return target?.type === AST_NODE_TYPES.CallExpression ? target : undefined;
}

function methodOf(call: TSESTree.CallExpression): string | undefined {
  return call.callee.type === AST_NODE_TYPES.MemberExpression ? memberName(call.callee) : undefined;
}

function chainLimit(context: Context, call: TSESTree.CallExpression): boolean {
  return (
    PAGE_KEYS.has(methodOf(call)) &&
    call.arguments.length === 1 &&
    limitsRows(context, call.arguments[0])
  );
}

function isPageCall(context: Context, node: MaybeNode): boolean {
  const start = asCall(skipped(node));
  const calls = chainOf(start, ({ callee }) =>
    callee.type === AST_NODE_TYPES.MemberExpression ? asCall(callee.object) : undefined,
  );
  const grown = calls.findIndex((call) => GROWS.has(methodOf(call)));
  const kept = grown < 0 ? calls : calls.slice(0, grown);
  return kept.some(
    (call) =>
      chainLimit(context, call) || call.arguments.some((argument) => pageOption(context, argument)),
  );
}

function isRowsPattern(pattern: TSESTree.Node, name: TSESTree.Node): boolean {
  if (pattern.type === AST_NODE_TYPES.ArrayPattern) {
    return pattern.elements[0] === name;
  }
  return (
    pattern.type === AST_NODE_TYPES.ObjectPattern &&
    pattern.properties.some((property) => property.value === name && ROWS.has(staticKey(property)))
  );
}

function destructuredPage(context: Context, identifier: TSESTree.Identifier): MaybeNode {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  if (definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const { id, init } = definition.node;
  return isRowsPattern(id, definition.name) ? (init ?? undefined) : undefined;
}

function rowsOf(context: Context, target: TSESTree.Node): MaybeNode {
  if (target.type === AST_NODE_TYPES.Identifier) {
    return destructuredPage(context, target);
  }
  return target.type === AST_NODE_TYPES.MemberExpression && ROWS.has(memberName(target))
    ? target.object
    : target;
}

export function isPageOfRows(context: Context, target: TSESTree.Node): boolean {
  const page = rowsOf(context, target);
  return page !== undefined && isPageCall(context, resolvedValue(context, page));
}

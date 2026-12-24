import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../rules/analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../rules/security/security-values.mts';
import { isPlainObject, valueOf } from '../support/objects.mts';
import { hasCommentIn, replacing, type FixPlan } from '../support/ranges.mts';

const QUERY = 'query';
const OFF = 'false';
const KEPT_TYPEORM = "['error', 'warn']";
const ALL_BUT_QUERY = "['log', 'info', 'warn', 'error', 'schema', 'migration']";
const LOG_METHODS = new Set(['log', 'info']);
const LOGGER_OWNERS = new Set(['console', 'logger', 'log']);

function stringOf(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'string'
    ? node.value
    : undefined;
}

function isLiteralValue(node: TSESTree.Node, value: unknown): boolean {
  return node.type === AST_NODE_TYPES.Literal && node.value === value;
}

function logMember(node: TSESTree.Node): boolean {
  const target = unwrapped(node);
  const owner =
    target.type === AST_NODE_TYPES.MemberExpression ? unwrapped(target.object) : undefined;
  return (
    target.type === AST_NODE_TYPES.MemberExpression &&
    owner?.type === AST_NODE_TYPES.Identifier &&
    LOGGER_OWNERS.has(owner.name) &&
    LOG_METHODS.has(memberName(target) ?? '')
  );
}

function soleExpression(
  body: TSESTree.BlockStatement | TSESTree.Expression,
): TSESTree.Node | undefined {
  const statements = body.type === AST_NODE_TYPES.BlockStatement ? body.body : [body];
  const [only] = statements;
  if (statements.length !== 1) {
    return undefined;
  }
  return only?.type === AST_NODE_TYPES.ExpressionStatement ? only.expression : only;
}

function forwardsToLog(node: TSESTree.Node | undefined, name: string): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    logMember(node.callee) &&
    node.arguments.length === 1 &&
    node.arguments[0]?.type === AST_NODE_TYPES.Identifier &&
    node.arguments[0].name === name
  );
}

function isPlainLogFunction(node: TSESTree.Node): boolean {
  if (!isFunctionNode(node) || node.async || node.generator) {
    return false;
  }
  const [param] = node.params;
  return (
    node.params.length === 1 &&
    param?.type === AST_NODE_TYPES.Identifier &&
    forwardsToLog(soleExpression(node.body), param.name)
  );
}

function listedStrings(array: TSESTree.ArrayExpression): string[] | undefined {
  const names = array.elements.map((element) => stringOf(element ?? undefined));
  return names.every((name) => name !== undefined) ? names : undefined;
}

function levelsText(
  context: Context,
  array: TSESTree.ArrayExpression,
  levels: ReadonlySet<string>,
) {
  return array.elements
    .flatMap((element) =>
      element !== null && !levels.has(String(stringOf(element)))
        ? [context.sourceCode.getText(element)]
        : [],
    )
    .join(', ');
}

function typeormArray(context: Context, array: TSESTree.ArrayExpression): string | undefined {
  const names = listedStrings(array);
  if (names === undefined) {
    return undefined;
  }
  if (names.includes('all')) {
    return ALL_BUT_QUERY;
  }
  const rest = levelsText(context, array, new Set([QUERY]));
  return rest === '' ? OFF : `[${rest}]`;
}

function replacingValue(context: Context, value: TSESTree.Node, text: string | undefined) {
  return text === undefined || hasCommentIn(context.sourceCode, value.range)
    ? undefined
    : replacing(value.range, text);
}

export function typeormLogging(context: Context, value: TSESTree.Node): FixPlan | undefined {
  if (isLiteralValue(value, true)) {
    return replacingValue(context, value, KEPT_TYPEORM);
  }
  if (isLiteralValue(value, 'all')) {
    return replacingValue(context, value, ALL_BUT_QUERY);
  }
  return value.type === AST_NODE_TYPES.ArrayExpression
    ? replacingValue(context, value, typeormArray(context, value))
    : undefined;
}

export function sequelizeLogging(context: Context, value: TSESTree.Node): FixPlan | undefined {
  const quiet = isLiteralValue(value, true) || logMember(value) || isPlainLogFunction(value);
  return quiet ? replacingValue(context, value, OFF) : undefined;
}

export function switchedOff(context: Context, value: TSESTree.Node): FixPlan | undefined {
  return isLiteralValue(value, true) ? replacingValue(context, value, OFF) : undefined;
}

export function mikroDebug(context: Context, value: TSESTree.Node): FixPlan | undefined {
  if (isLiteralValue(value, true)) {
    return replacingValue(context, value, OFF);
  }
  const names = value.type === AST_NODE_TYPES.ArrayExpression ? listedStrings(value) : undefined;
  if (value.type !== AST_NODE_TYPES.ArrayExpression || names === undefined) {
    return undefined;
  }
  const rest = levelsText(context, value, new Set([QUERY, 'query-params']));
  return replacingValue(context, value, rest === '' ? OFF : `[${rest}]`);
}

type LogEntry = 'query' | 'kept' | 'unknown';

function logEntryOf(entry: TSESTree.Node | undefined): LogEntry {
  const text = stringOf(entry);
  if (text !== undefined) {
    return text === QUERY ? 'query' : 'kept';
  }
  if (entry === undefined || !isPlainObject(entry)) {
    return 'unknown';
  }
  const emitted = valueOf(entry, 'emit');
  const emit = stringOf(emitted);
  const logsQuery = stringOf(valueOf(entry, 'level')) === QUERY;
  return logsQuery && (emit === 'stdout' || emitted === undefined) ? 'query' : 'kept';
}

export function prismaLog(context: Context, value: TSESTree.Node): FixPlan | undefined {
  if (value.type !== AST_NODE_TYPES.ArrayExpression) {
    return undefined;
  }
  const verdicts = value.elements.map((element) => logEntryOf(element ?? undefined));
  if (verdicts.includes('unknown')) {
    return undefined;
  }
  const text = value.elements
    .flatMap((element, index) =>
      element !== null && verdicts[index] === 'kept' ? [context.sourceCode.getText(element)] : [],
    )
    .join(', ');
  return replacingValue(context, value, `[${text}]`);
}

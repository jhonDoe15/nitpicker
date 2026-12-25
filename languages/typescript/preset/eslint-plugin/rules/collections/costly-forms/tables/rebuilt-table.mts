import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isPlainPath } from '../../../repeated-work/support/plain-paths.mts';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';
import { isShortList } from '../receivers/written/short-lists.mts';
import { calledMember, memberName, methodCallOn, outerOf, unwrapped } from '../repeated-runs.mts';
import { isBuiltPerItem } from './callers.mts';

type Build = TSESTree.CallExpression | TSESTree.NewExpression;

const KEPT_BY_KEY: ReadonlySet<string> = new Set(['Map', 'Set']);
const GROUPING: ReadonlySet<string> = new Set([
  'Map.groupBy',
  'Object.fromEntries',
  'Object.groupBy',
]);
const ITEM_STEPS: ReadonlySet<string | undefined> = new Set([
  'entries',
  'filter',
  'flatMap',
  'keys',
  'map',
  'slice',
  'toSorted',
  'values',
]);
const SEARCHES: ReadonlySet<string | undefined> = new Set(['get', 'has']);

function isDeclared(sourceCode: FileContext['sourceCode'], name: TSESTree.Identifier): boolean {
  const variable = variableNamed(sourceCode, name);
  return variable !== undefined && variable.defs.length > 0;
}

function builtTable({ sourceCode }: FileContext, node: Build): string | undefined {
  const callee = unwrapped(node.callee);
  const name = sourceCode.getText(callee);
  const isNew = node.type === AST_NODE_TYPES.NewExpression;
  if (!(isNew ? KEPT_BY_KEY : GROUPING).has(name)) {
    return undefined;
  }
  const named = callee.type === AST_NODE_TYPES.MemberExpression ? callee.object : callee;
  const isGlobal = named.type === AST_NODE_TYPES.Identifier && !isDeclared(sourceCode, named);
  return isGlobal ? `${isNew ? 'new ' : ''}${name}` : undefined;
}

function spreadList({ elements }: TSESTree.ArrayExpression): TSESTree.Node | undefined {
  const [only, more] = elements;
  return more === undefined && only?.type === AST_NODE_TYPES.SpreadElement
    ? only.argument
    : undefined;
}

function steppedList(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const member = calledMember(call);
  if (member === undefined || !ITEM_STEPS.has(memberName(member))) {
    return undefined;
  }
  return nameOf(unwrapped(member.object)) === 'Object' ? call.arguments[0] : member.object;
}

function walkedList(given: TSESTree.Node): TSESTree.Node | undefined {
  const steps = [unwrapped(given)];
  for (const step of steps) {
    if (
      step.type !== AST_NODE_TYPES.ArrayExpression &&
      step.type !== AST_NODE_TYPES.CallExpression
    ) {
      return isPlainPath(step) ? step : undefined;
    }
    const list =
      step.type === AST_NODE_TYPES.ArrayExpression ? spreadList(step) : steppedList(step);
    if (list !== undefined) {
      steps.push(unwrapped(list));
    }
  }
  return undefined;
}

function isKeyedRead(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  const member = outer.parent;
  return (
    member?.type === AST_NODE_TYPES.MemberExpression &&
    member.computed &&
    member.object === outer &&
    !isAssignmentTarget(member)
  );
}

function isSearch(node: TSESTree.Node): boolean {
  const method = methodCallOn(node);
  return (method?.call !== undefined && SEARCHES.has(method.name)) || isKeyedRead(node);
}

function hasOnlySearches({ references }: TSESLint.Scope.Variable): boolean {
  const reads = references.filter(({ init }) => init !== true);
  return reads.length > 0 && reads.every(({ identifier }) => isSearch(identifier));
}

function isOnlySearched({ sourceCode }: FileContext, node: TSESTree.Node): boolean {
  const holder = outerOf(node).parent;
  if (holder?.type !== AST_NODE_TYPES.VariableDeclarator) {
    return isSearch(node);
  }
  const { id, parent } = holder;
  if (id.type !== AST_NODE_TYPES.Identifier || parent.kind !== 'const') {
    return false;
  }
  const variable = variableNamed(sourceCode, id);
  return variable !== undefined && hasOnlySearches(variable);
}

export function rebuiltTable(
  module: FileContext,
  node: Build,
): TSESLint.ReportDescriptor<'rebuiltTable'> | undefined {
  const table = builtTable(module, node);
  const [given] = node.arguments;
  if (table === undefined || given === undefined || !isOnlySearched(module, node)) {
    return undefined;
  }
  const list = walkedList(given);
  const isRebuilt =
    list !== undefined && !isShortList(module, list) && isBuiltPerItem(module, node, given);
  return isRebuilt
    ? { node, messageId: 'rebuiltTable', data: { table, list: module.sourceCode.getText(list) } }
    : undefined;
}

import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../../typed/node-views.mts';
import { contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import {
  memberName,
  methodCallOn,
  outerOf,
  repeats,
  someNode,
  unwrapped,
} from '../repeated-runs.mts';
import { isDedupe } from '../keyed-lookup.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';
import { isRepeated } from '../scans/repetition.mts';
import { carries } from './carried-keys.mts';
import { callbackComparison, type Comparison } from './comparison.mts';

type Finding = TSESLint.ReportDescriptor<'listAsMap'>;

const { DefinitionType } = TSESLint.Scope;

const SEARCHES = new Set(['find', 'findIndex', 'findLast', 'findLastIndex', 'some']);
const REDUCERS = new Set(['reduce', 'reduceRight']);

type Collected = {
  readonly variable: TSESLint.Scope.Variable;
  readonly boundary: TSESTree.Node;
};

function isEmptyArray(
  node: TSESTree.VariableDeclarator['init'] | TSESTree.CallExpressionArgument | undefined,
): boolean {
  const value = node ? unwrapped(node) : undefined;
  return value?.type === AST_NODE_TYPES.ArrayExpression && value.elements.length === 0;
}

function startsEmpty(fn: TSESTree.Node): boolean {
  const call = outerOf(fn).parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(call.callee);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    REDUCERS.has(memberName(callee) ?? '') &&
    isEmptyArray(call.arguments[1])
  );
}

function collectedAs(
  variable: TSESLint.Scope.Variable,
  definition: TSESLint.Scope.Definition,
): Collected | undefined {
  if (definition.type === DefinitionType.Variable) {
    return isEmptyArray(definition.node.init)
      ? { variable, boundary: definition.parent }
      : undefined;
  }
  if (definition.type !== DefinitionType.Parameter || !isFunction(definition.node)) {
    return undefined;
  }
  const fn = definition.node;
  return fn.params[0] === definition.name && startsEmpty(fn)
    ? { variable, boundary: fn.parent }
    : undefined;
}

function collectedList(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): Collected | undefined {
  const variable = variableNamed(sourceCode, identifier);
  const definition = variable?.defs[0];
  return variable && definition && collectedAs(variable, definition);
}

const KEEPS = 'keeps';
const OTHER = 'other';

type Use = 'adds' | typeof KEEPS | typeof OTHER;

function assignedItem(member: TSESTree.MemberExpression): TSESTree.Node | undefined {
  const { parent } = member;
  return parent.type === AST_NODE_TYPES.AssignmentExpression && parent.left === member
    ? parent.right
    : undefined;
}

function callUse(
  sourceCode: SourceCode,
  { name, call }: { name: string | undefined; call: TSESTree.CallExpression },
  comparison: Comparison,
): Use {
  const [added] = call.arguments;
  if (name === 'push' && added && carries(sourceCode, added, comparison)) {
    return 'adds';
  }
  return SEARCHES.has(name ?? '') ? KEEPS : OTHER;
}

function memberUse(
  sourceCode: SourceCode,
  member: TSESTree.MemberExpression,
  comparison: Comparison,
): Use {
  const item = assignedItem(member);
  if (item !== undefined) {
    return carries(sourceCode, item, comparison) ? KEEPS : OTHER;
  }
  return isAssignmentTarget(member) ? OTHER : KEEPS;
}

function useOf(sourceCode: SourceCode, node: TSESTree.Node, comparison: Comparison): Use {
  if (node.parent?.type === AST_NODE_TYPES.ReturnStatement) {
    return KEEPS;
  }
  const method = methodCallOn(node);
  if (method === undefined) {
    return OTHER;
  }
  return method.call === undefined
    ? memberUse(sourceCode, method.member, comparison)
    : callUse(sourceCode, { name: method.name, call: method.call }, comparison);
}

function isCollectedByKey(
  sourceCode: SourceCode,
  { variable, boundary }: Collected,
  { call, comparison }: { call: TSESTree.CallExpression; comparison: Comparison },
): boolean {
  function addsOnly(repeating: TSESTree.Node): boolean {
    const uses = variable.references
      .filter((reference) => !reference.init && contains(repeating, reference.identifier))
      .map((reference) => useOf(sourceCode, reference.identifier, comparison));
    return uses.includes('adds') && !uses.includes(OTHER);
  }
  return sourceCode
    .getAncestors(call)
    .filter((node) => repeats(node) && !contains(node, boundary))
    .slice(0, 1)
    .some(addsOnly);
}

function keyChanges(sourceCode: SourceCode, call: TSESTree.Node, keys: readonly string[]): boolean {
  const owner = sourceCode.getAncestors(call).findLast(isFunction) ?? sourceCode.ast;
  return someNode(owner, (node) => {
    const name = node.type === AST_NODE_TYPES.MemberExpression ? memberName(node) : undefined;
    return name !== undefined && keys.includes(name) && isAssignmentTarget(node);
  });
}

type Sought = {
  readonly receiver: TSESTree.Identifier;
  readonly comparison: Comparison;
};

function soughtBy(call: TSESTree.CallExpression): Sought | undefined {
  const callee = unwrapped(call.callee);
  const [callback, more] = call.arguments;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || !callback || more !== undefined) {
    return undefined;
  }
  if (!SEARCHES.has(memberName(callee) ?? '')) {
    return undefined;
  }
  const receiver = unwrapped(callee.object);
  const comparison = callbackComparison(callback);
  return receiver.type === AST_NODE_TYPES.Identifier && comparison
    ? { receiver, comparison }
    : undefined;
}

function isKeyedCollection(
  context: FileContext,
  call: TSESTree.CallExpression,
  { receiver, comparison }: Sought,
): boolean {
  const collected = collectedList(context.sourceCode, receiver);
  if (collected === undefined || !isRepeated(context, call, collected.boundary)) {
    return false;
  }
  if (isDedupe(context.sourceCode, call, { list: receiver, compared: comparison.compared })) {
    return false;
  }
  return (
    isCollectedByKey(context.sourceCode, collected, { call, comparison }) &&
    !keyChanges(context.sourceCode, call, comparison.keys)
  );
}

export function listAsMap(
  context: FileContext,
  call: TSESTree.CallExpression,
): Finding | undefined {
  const sought = soughtBy(call);
  if (sought === undefined || !isKeyedCollection(context, call, sought)) {
    return undefined;
  }
  return {
    node: call,
    messageId: 'listAsMap',
    data: { name: sought.receiver.name, key: sought.comparison.keys.join(' and ') },
  };
}

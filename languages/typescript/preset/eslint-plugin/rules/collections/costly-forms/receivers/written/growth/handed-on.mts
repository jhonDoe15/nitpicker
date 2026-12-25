import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../../../analysis/constant-resolution.mts';
import { isNode, type FileContext } from '../../../../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../../../../typed/syntax-views.mts';
import { patternIdentifiers } from '../../../../../loops/repeats/loop-names.mts';
import { memberName, outerOf, unwrapped } from '../../../repeated-runs.mts';

const { DefinitionType } = TSESLint.Scope;
const ITEM_READS: ReadonlySet<string | undefined> = new Set([
  'at',
  'entries',
  'find',
  'findLast',
  'values',
]);

export const ITEM_FIRST: ReadonlySet<string | undefined> = new Set([
  'every',
  'filter',
  'find',
  'flatMap',
  'forEach',
  'map',
  'some',
]);

function isItemRead(
  call: TSESTree.CallExpression,
  callee: TSESTree.Node,
  member: TSESTree.Node,
): boolean {
  return (
    call.callee === callee &&
    member.type === AST_NODE_TYPES.MemberExpression &&
    ITEM_READS.has(memberName(member))
  );
}

export function partAbove(node: TSESTree.Node): TSESTree.Node | undefined {
  const outer = outerOf(node);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.MemberExpression) {
    return parent.object === outer ? parent : undefined;
  }
  return parent?.type === AST_NODE_TYPES.CallExpression && isItemRead(parent, outer, node)
    ? parent
    : undefined;
}

function namesIn(pattern: TSESTree.Node | undefined): TSESTree.Identifier[] {
  return pattern === undefined ? [] : patternIdentifiers(pattern);
}

function definedBy(variable: TSESLint.Scope.Variable | undefined): unknown {
  const definition = variable?.defs[0];
  return definition?.type === DefinitionType.Variable ? definition.node.init : definition?.node;
}

function calledFunction(module: FileContext, callee: TSESTree.Node): FunctionNode | undefined {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const made = definedBy(findVariable(module, callee, callee.name));
  return isNode(made) && isFunction(made) ? made : undefined;
}

function namesInCall(
  module: FileContext,
  call: TSESTree.CallExpression,
  part: TSESTree.Node,
): TSESTree.Identifier[] {
  if (call.callee === part) {
    const [callback] = call.arguments;
    const isWalk =
      part.type === AST_NODE_TYPES.MemberExpression && ITEM_FIRST.has(memberName(part));
    return isWalk && callback && isFunction(callback) ? namesIn(callback.params[0]) : [];
  }
  const index = call.arguments.findIndex((argument) => argument === part);
  return namesIn(calledFunction(module, unwrapped(call.callee))?.params[index]);
}

function namesOfItem({ left }: TSESTree.ForOfStatement): TSESTree.Identifier[] {
  return patternIdentifiers(
    left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left,
  );
}

export function namesGiven(module: FileContext, part: TSESTree.Node): TSESTree.Identifier[] {
  const { parent } = part;
  if (parent?.type === AST_NODE_TYPES.CallExpression) {
    return namesInCall(module, parent, part);
  }
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === part) {
    return patternIdentifiers(parent.id);
  }
  return parent?.type === AST_NODE_TYPES.ForOfStatement ? namesOfItem(parent) : [];
}

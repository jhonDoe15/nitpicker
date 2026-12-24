import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calledMember,
  memberName,
  someNode,
} from '../../../collections/costly-forms/repeated-runs.mts';
import { variableNamed, type SourceCode } from '../../../typed/node-views.mts';
import { isFunction, unwrapped } from '../../../typed/syntax-views.mts';

const MAX_LINKS = 3;

function initializerOf(sourceCode: SourceCode, node: TSESTree.Identifier) {
  const declarator = variableNamed(sourceCode, node)?.defs[0]?.node;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.parent.kind === 'const'
    ? (declarator.init ?? undefined)
    : undefined;
}

function mapsOver(node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    node.callee.object.type === AST_NODE_TYPES.Identifier &&
    node.callee.object.name === name &&
    memberName(node.callee) === 'map'
  );
}

export function isMappedFrom(
  sourceCode: SourceCode,
  list: TSESTree.Node,
  source: TSESTree.Node,
  depth = 0,
): boolean {
  const value = unwrapped(list);
  const origin = unwrapped(source);
  if (value.type !== AST_NODE_TYPES.Identifier || origin.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const init = initializerOf(sourceCode, value);
  if (init === undefined) {
    return false;
  }
  return (
    someNode(init, (child) => mapsOver(child, origin.name)) ||
    (depth < MAX_LINKS &&
      someNode(
        init,
        (child) =>
          child.type === AST_NODE_TYPES.Identifier &&
          isMappedFrom(sourceCode, child, origin, depth + 1),
      ))
  );
}

function isElementEquality(
  sourceCode: SourceCode,
  callback: TSESTree.Node,
  other: string,
): boolean {
  if (!isFunction(callback) || callback.body.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const [element, index] = callback.params.map((param) => sourceCode.getText(param));
  const { left, right, operator } = callback.body;
  const sides = [sourceCode.getText(left), sourceCode.getText(right)];
  return (
    operator === '===' &&
    element !== undefined &&
    sides.includes(element) &&
    sides.includes(`${other}[${index ?? ''}]`)
  );
}

export function isSequenceEquality(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  other: TSESTree.Node,
): boolean {
  const member = calledMember(call);
  const [callback] = call.arguments;
  const guard = call.parent;
  if (
    member === undefined ||
    memberName(member) !== 'every' ||
    callback === undefined ||
    guard.type !== AST_NODE_TYPES.LogicalExpression ||
    guard.operator !== '&&' ||
    guard.right !== call
  ) {
    return false;
  }
  const names = [sourceCode.getText(member.object), sourceCode.getText(other)];
  const lengths = names.map((name) => `${name}.length`);
  return (
    guard.left.type === AST_NODE_TYPES.BinaryExpression &&
    guard.left.operator === '===' &&
    [guard.left.left, guard.left.right].every((side) =>
      lengths.includes(sourceCode.getText(side)),
    ) &&
    sourceCode.getText(guard.left.left) !== sourceCode.getText(guard.left.right) &&
    isElementEquality(sourceCode, callback, names[1] ?? '')
  );
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calledMember, memberName } from '../../../collections/costly-forms/repeated-runs.mts';
import { constantInitializer, type SourceCode } from '../../../typed/node-views.mts';
import { isFunction, unwrapped } from '../../../typed/syntax-views.mts';

const MAX_LINKS = 3;

const KEEPING_STEPS = new Set(['map', 'join', 'split', 'trim']);

function follows(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  origin: string,
  links: number,
): boolean {
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return follows(sourceCode, value.argument, origin, links);
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    const init = links < MAX_LINKS ? constantInitializer(sourceCode, value) : undefined;
    return init !== undefined && follows(sourceCode, init, origin, links + 1);
  }
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  if (value.callee.type !== AST_NODE_TYPES.MemberExpression) {
    const [only, ...others] = value.arguments;
    return only !== undefined && others.length === 0 && follows(sourceCode, only, origin, links);
  }
  const { object } = value.callee;
  const step = String(memberName(value.callee));
  const mapsOrigin =
    step === 'map' && object.type === AST_NODE_TYPES.Identifier && object.name === origin;
  return mapsOrigin || (KEEPING_STEPS.has(step) && follows(sourceCode, object, origin, links));
}

export function isMappedFrom(
  sourceCode: SourceCode,
  list: TSESTree.Node,
  source: TSESTree.Node,
): boolean {
  const value = unwrapped(list);
  const origin = unwrapped(source);
  return (
    value.type === AST_NODE_TYPES.Identifier &&
    origin.type === AST_NODE_TYPES.Identifier &&
    follows(sourceCode, value, origin.name, 0)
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

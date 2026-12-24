import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, numberValue, outerOf, unwrapped } from '../../repeated-runs.mts';

export type ExtremeForm = {
  readonly direction: 'first' | 'last';
  readonly replaced: TSESTree.Node;
  readonly destructured?: {
    readonly range: TSESTree.Range;
    readonly id: TSESTree.Node;
    readonly element: TSESTree.Identifier;
  };
};

const FIRST = 'first';
const LAST = 'last';

function directionOf(
  call: TSESTree.CallExpression,
  name: string | undefined,
): ExtremeForm['direction'] {
  const last = name === 'pop' || (name === 'at' && numberValue(call.arguments[0]) === -1);
  return last ? LAST : FIRST;
}

function methodForm(member: TSESTree.MemberExpression): ExtremeForm | undefined {
  const call = member.parent;
  return call.type === AST_NODE_TYPES.CallExpression && !call.optional && !member.optional
    ? { direction: directionOf(call, memberName(member)), replaced: call }
    : undefined;
}

function memberForm(member: TSESTree.MemberExpression): ExtremeForm | undefined {
  if (!member.computed) {
    return methodForm(member);
  }
  return member.optional ? undefined : { direction: FIRST, replaced: member };
}

function destructuringForm(
  call: TSESTree.CallExpression,
  declarator: TSESTree.Node,
): ExtremeForm | undefined {
  const id =
    declarator.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.ArrayPattern &&
    declarator.id.typeAnnotation === undefined
      ? declarator.id
      : undefined;
  const element = id?.elements[0];
  return id !== undefined && element?.type === AST_NODE_TYPES.Identifier
    ? {
        direction: FIRST,
        replaced: call,
        destructured: { range: declarator.range, id, element },
      }
    : undefined;
}

export function extremeForm(call: TSESTree.CallExpression): ExtremeForm | undefined {
  const { parent } = call;
  if (outerOf(call) !== call || call.optional) {
    return undefined;
  }
  return parent.type === AST_NODE_TYPES.MemberExpression
    ? memberForm(parent)
    : destructuringForm(call, parent);
}

export function hasOptionalContinuation(node: TSESTree.Node): boolean {
  const next = node.parent;
  return (
    (next?.type === AST_NODE_TYPES.MemberExpression ||
      next?.type === AST_NODE_TYPES.CallExpression) &&
    next.optional &&
    unwrapped(next.type === AST_NODE_TYPES.MemberExpression ? next.object : next.callee) === node
  );
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../../analysis/constant-resolution.mts';
import { memberName, unwrapped } from '../../../security/security-values.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';

function returnedValue(callback: FunctionNode): TSESTree.Node | undefined {
  const { body } = callback;
  const single =
    body.type === AST_NODE_TYPES.BlockStatement && body.body.length === 1
      ? body.body[0]
      : undefined;
  const value = single?.type === AST_NODE_TYPES.ReturnStatement ? single.argument : body;
  return value === null || value.type === AST_NODE_TYPES.BlockStatement
    ? undefined
    : unwrapped(value);
}

function memberField(param: TSESTree.Identifier, value: TSESTree.Node): string | undefined {
  if (value.type !== AST_NODE_TYPES.MemberExpression || value.computed) {
    return undefined;
  }
  const object = unwrapped(value.object);
  return object.type === AST_NODE_TYPES.Identifier && object.name === param.name
    ? memberName(value)
    : undefined;
}

function onlyProperty(param: TSESTree.Parameter | undefined): TSESTree.Property | undefined {
  const [only, ...rest] = param?.type === AST_NODE_TYPES.ObjectPattern ? param.properties : [];
  return rest.length === 0 && only?.type === AST_NODE_TYPES.Property && !only.computed
    ? only
    : undefined;
}

function patternField(
  param: TSESTree.Parameter | undefined,
  value: TSESTree.Node,
): string | undefined {
  const only = onlyProperty(param);
  const isReturned =
    only?.value.type === AST_NODE_TYPES.Identifier &&
    value.type === AST_NODE_TYPES.Identifier &&
    value.name === only.value.name;
  return isReturned && only.key.type === AST_NODE_TYPES.Identifier ? only.key.name : undefined;
}

function soleField(callback: FunctionNode): string | undefined {
  const [param] = callback.params;
  const value = returnedValue(callback);
  if (value === undefined) {
    return undefined;
  }
  return param?.type === AST_NODE_TYPES.Identifier
    ? memberField(param, value)
    : patternField(param, value);
}

export type MappedField = { readonly call: TSESTree.CallExpression; readonly field: string };

export function methodCallOn(
  read: TSESTree.Node,
  name: string,
): TSESTree.CallExpression | undefined {
  const member = read.parent;
  if (member?.type !== AST_NODE_TYPES.MemberExpression || member.object !== read) {
    return undefined;
  }
  const call = member.parent;
  const isCalled = call.type === AST_NODE_TYPES.CallExpression && call.callee === member;
  return isCalled && memberName(member) === name ? call : undefined;
}

export function mappedField(read: TSESTree.Node): MappedField | undefined {
  const call = methodCallOn(read, 'map');
  if (call === undefined) {
    return undefined;
  }
  const [callback] = call.arguments;
  const field = isFunctionNode(callback) ? soleField(callback) : undefined;
  return field === undefined ? undefined : { call, field };
}

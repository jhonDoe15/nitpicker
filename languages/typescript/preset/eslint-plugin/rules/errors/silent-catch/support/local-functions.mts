import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { type FunctionNode, isFunction } from '../../../typed/syntax-views.mts';
import { memberName, unwrap } from './names.mts';
import { variableOf } from './scope.mts';
import type { SourceCode } from '../../../typed/node-views.mts';

const { DefinitionType } = TSESLint.Scope;
const SAYS_LOG = /^#?log|Log/u;

function functionOf(node: TSESTree.Node | undefined): FunctionNode | undefined {
  const value = node === undefined ? undefined : unwrap(node);
  return value !== undefined && isFunction(value) ? value : undefined;
}

function isSealed(member: TSESTree.ClassElement): boolean {
  return (
    ('static' in member && member.static) ||
    ('accessibility' in member && member.accessibility === 'private') ||
    ('key' in member && member.key.type === AST_NODE_TYPES.PrivateIdentifier)
  );
}

function mayBeOverridden(
  member: TSESTree.ClassElement,
  found: FunctionNode,
  name: string,
): boolean {
  const empty = found.body.type === AST_NODE_TYPES.BlockStatement && found.body.body.length === 0;
  const offered =
    'accessibility' in member && member.accessibility === 'protected' && !SAYS_LOG.test(name);
  return offered || (empty && !isSealed(member));
}

type Member = TSESTree.MethodDefinition | TSESTree.PropertyDefinition;

function isNamedMember(member: TSESTree.ClassElement, name: string): member is Member {
  const holds =
    member.type === AST_NODE_TYPES.MethodDefinition ||
    member.type === AST_NODE_TYPES.PropertyDefinition;
  if (!holds) {
    return false;
  }
  const { key } = member;
  const written =
    key.type === AST_NODE_TYPES.Identifier || key.type === AST_NODE_TYPES.PrivateIdentifier;
  return written && key.name === name;
}

function classMember(call: TSESTree.CallExpression, name: string): FunctionNode | undefined {
  const body = ancestorsOf(call).find((ancestor) => ancestor.type === AST_NODE_TYPES.ClassBody);
  const member = body?.body.find((each) => isNamedMember(each, name));
  if (member === undefined) {
    return undefined;
  }
  const found = functionOf(member.value ?? undefined);
  return found === undefined || mayBeOverridden(member, found, name) ? undefined : found;
}

function definedFunction(def: TSESLint.Scope.Definition): FunctionNode | undefined {
  if (def.type === DefinitionType.Variable) {
    return functionOf(def.node.init ?? undefined);
  }
  return def.type === DefinitionType.FunctionName ? functionOf(def.name.parent) : undefined;
}

function declaredFunction(
  sourceCode: SourceCode,
  callee: TSESTree.Identifier,
): FunctionNode | undefined {
  for (const def of variableOf(sourceCode, callee)?.defs ?? []) {
    const found = definedFunction(def);
    if (found !== undefined && def.name !== callee) {
      return found;
    }
  }
  return undefined;
}

export function localFunction(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): FunctionNode | undefined {
  const callee = unwrap(call.callee);
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return declaredFunction(sourceCode, callee);
  }
  const own =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.ThisExpression;
  const name = own ? memberName(callee) : undefined;
  return name === undefined ? undefined : classMember(call, name);
}

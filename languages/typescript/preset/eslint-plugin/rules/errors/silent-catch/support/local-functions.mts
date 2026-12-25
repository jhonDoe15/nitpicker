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

function mayBeOverridden(
  member: TSESTree.ClassElement,
  found: FunctionNode,
  name: string,
): boolean {
  const empty = found.body.type === AST_NODE_TYPES.BlockStatement && found.body.body.length === 0;
  const sealed =
    ('static' in member && member.static) ||
    ('accessibility' in member && member.accessibility === 'private') ||
    ('key' in member && member.key.type === AST_NODE_TYPES.PrivateIdentifier);
  const offered =
    'accessibility' in member && member.accessibility === 'protected' && !SAYS_LOG.test(name);
  return offered || (empty && !sealed);
}

function classMember(call: TSESTree.CallExpression, name: string): FunctionNode | undefined {
  const body = ancestorsOf(call).find((ancestor) => ancestor.type === AST_NODE_TYPES.ClassBody);
  for (const member of body?.body ?? []) {
    const named =
      (member.type === AST_NODE_TYPES.MethodDefinition ||
        member.type === AST_NODE_TYPES.PropertyDefinition) &&
      (member.key.type === AST_NODE_TYPES.Identifier ||
        member.key.type === AST_NODE_TYPES.PrivateIdentifier) &&
      member.key.name === name;
    if (named) {
      const found = functionOf(member.value ?? undefined);
      return found === undefined || mayBeOverridden(member, found, name) ? undefined : found;
    }
  }
  return undefined;
}

function declaredFunction(
  sourceCode: SourceCode,
  callee: TSESTree.Identifier,
): FunctionNode | undefined {
  for (const def of variableOf(sourceCode, callee)?.defs ?? []) {
    let found: FunctionNode | undefined;
    if (def.type === DefinitionType.Variable) {
      found = functionOf(def.node.init ?? undefined);
    } else if (def.type === DefinitionType.FunctionName) {
      found = functionOf(def.name.parent);
    }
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

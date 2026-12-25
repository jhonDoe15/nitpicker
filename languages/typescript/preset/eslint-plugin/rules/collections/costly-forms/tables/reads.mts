import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isFunction, type FunctionNode } from '../../../typed/syntax-views.mts';
import { allNodes, outerOf } from '../repeated-runs.mts';

const { DefinitionType } = TSESLint.Scope;
const OPEN_ENDED = new Set<string>(['DoWhileStatement', 'WhileStatement']);

function memberOf(name: TSESTree.Node): TSESTree.MemberExpression | undefined {
  const outer = outerOf(name);
  const member = outer.parent;
  return member?.type === AST_NODE_TYPES.MemberExpression && member.object === outer
    ? member
    : undefined;
}

function isCalled(member: TSESTree.Node): boolean {
  const read = outerOf(member);
  return read.parent?.type === AST_NODE_TYPES.CallExpression && read.parent.callee === read;
}

export function isMemberRead(name: TSESTree.Node): boolean {
  const member = memberOf(name);
  return member !== undefined && !isCalled(member);
}

export function isMethodOwner(name: TSESTree.Node): boolean {
  const member = memberOf(name);
  return member !== undefined && isCalled(member);
}

export function isPolling(code: TSESTree.Node): boolean {
  return (
    OPEN_ENDED.has(code.type) &&
    allNodes(code).some(({ type }) => type === AST_NODE_TYPES.AwaitExpression)
  );
}

export function functionMade(definition: TSESLint.Scope.Definition): FunctionNode | undefined {
  if (definition.type === DefinitionType.Variable) {
    const { init } = definition.node;
    return definition.parent.kind === 'const' && init !== null && isFunction(init)
      ? init
      : undefined;
  }
  return definition.type === DefinitionType.FunctionName && isFunction(definition.node)
    ? definition.node
    : undefined;
}

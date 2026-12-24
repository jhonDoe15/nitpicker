import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../analysis/constant-resolution.mts';
import {
  callName,
  memberName,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { ancestorsOf, nameOf, type FunctionNode } from '../../../typed/node-views.mts';

type MaybeNode = TSESTree.Node | undefined;

const { DefinitionType } = TSESLint.Scope;
const CHUNK_NAME = /chunk|batch|partition|paginat/iu;
const ITERATING = new Set<string | undefined>([
  'map',
  'forEach',
  'flatMap',
  'reduce',
  'every',
  'some',
]);

export function constInit(context: Context, identifier: TSESTree.Identifier): MaybeNode {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  const variable = definition?.type === DefinitionType.Variable ? definition : undefined;
  return variable?.node.id.type === AST_NODE_TYPES.Identifier && variable.parent.kind === 'const'
    ? unwrapped(variable.node.init ?? undefined)
    : undefined;
}

function compiledName(call: TSESTree.CallExpression): string | undefined {
  const callee = unwrapped(call.callee);
  const last =
    callee.type === AST_NODE_TYPES.SequenceExpression ? callee.expressions.at(-1) : undefined;
  if (last?.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const name = memberName(last);
  return name === 'default' ? nameOf(last.object) : name;
}

export function isChunkCall(node: MaybeNode): boolean {
  const target = unwrapped(node);
  return (
    target?.type === AST_NODE_TYPES.CallExpression &&
    CHUNK_NAME.test(callName(target) ?? compiledName(target) ?? '')
  );
}

export function chunkedCallback(context: Context, fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    !call.arguments.some((argument) => argument === fn)
  ) {
    return false;
  }
  if (isChunkCall(call)) {
    return true;
  }
  const callee = unwrapped(call.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression || !ITERATING.has(memberName(callee))) {
    return false;
  }
  const owner = unwrapped(callee.object);
  return (
    isChunkCall(owner) ||
    (owner.type === AST_NODE_TYPES.Identifier && isChunkCall(constInit(context, owner)))
  );
}

export function chunkedLoop(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some(
    (ancestor) => ancestor.type === AST_NODE_TYPES.ForOfStatement && isChunkCall(ancestor.right),
  );
}

export function decorated(fn: FunctionNode): boolean {
  const method = fn.parent.type === AST_NODE_TYPES.MethodDefinition ? fn.parent : undefined;
  return (method?.decorators ?? []).some((decorator) => CHUNK_NAME.test(decoratorName(decorator)));
}

function decoratorName(decorator: TSESTree.Decorator): string {
  const expression = unwrapped(decorator.expression);
  const callee =
    expression.type === AST_NODE_TYPES.CallExpression ? unwrapped(expression.callee) : expression;
  const name =
    callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : nameOf(callee);
  return name ?? '';
}

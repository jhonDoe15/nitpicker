import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { referencesOf } from '../../../analysis/constant-resolution.mts';
import { outermostWrapper } from '../../../analysis/ancestry/ancestry.mts';
import { importedFunction, type ModuleBindings } from '../../imported-names.mts';
import { memberName, type Context } from '../../security-values.mts';
import { configState, isAbsent } from '../http-config.mts';

const PASSED_ON = 'passed on';

type Fate = 'limited' | 'sent' | typeof PASSED_ON;
type Next = Fate | readonly TSESTree.Node[];
type MethodCall = { readonly call: TSESTree.CallExpression; readonly name: string | undefined };

const ORDER: readonly Fate[] = ['limited', PASSED_ON, 'sent'];
const METHODS = new Set(['get', 'post', 'put', 'patch', 'delete', 'del', 'head']);
const SENDING = new Set<string | undefined>(['then', 'end', 'catch']);
const LIMITS = ['response', 'deadline', 'upload'];
const WRAPPERS = new Set<string>([
  'TSAsExpression',
  'TSNonNullExpression',
  'TSSatisfiesExpression',
]);

function hasLimit(context: Context, [limit]: readonly TSESTree.Node[]): boolean {
  return !isAbsent(context, limit) && configState(context, limit, LIMITS) !== 'missing';
}

function calledOn(request: TSESTree.Node): MethodCall | undefined {
  const member = request.parent;
  const call = member?.parent;
  return member?.type === AST_NODE_TYPES.MemberExpression &&
    member.object === request &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee === member
    ? { call, name: memberName(member) }
    : undefined;
}

function stepOf(context: Context, { call, name }: MethodCall): Fate | undefined {
  if (name === 'timeout') {
    return hasLimit(context, call.arguments) ? 'limited' : undefined;
  }
  if (name === 'use') {
    return PASSED_ON;
  }
  return SENDING.has(name) ? 'sent' : undefined;
}

function usesOf(context: Context, id: TSESTree.Identifier): TSESTree.Node[] {
  return referencesOf(context, id, id.name)
    .filter(({ init }) => init !== true)
    .map(({ identifier }) => identifier);
}

function endOf(context: Context, { parent }: TSESTree.Node): Next {
  if (parent?.type === AST_NODE_TYPES.AwaitExpression) {
    return 'sent';
  }
  if (parent?.type === AST_NODE_TYPES.ExpressionStatement) {
    return [];
  }
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? usesOf(context, parent.id)
    : PASSED_ON;
}

function nextOf(context: Context, node: TSESTree.Node): Next {
  const request = outermostWrapper(node, WRAPPERS);
  const method = calledOn(request);
  return method === undefined
    ? endOf(context, request)
    : (stepOf(context, method) ?? [method.call]);
}

function fateOf(context: Context, start: TSESTree.Node): Fate | undefined {
  const pending = new Set([start]);
  const fates = new Set<Fate>();
  for (const request of pending) {
    const next = nextOf(context, request);
    if (typeof next === 'string') {
      fates.add(next);
      continue;
    }
    for (const node of next) {
      pending.add(node);
    }
  }
  return ORDER.find((fate) => fates.has(fate));
}

export function unlimitedSuperagent(
  context: Context,
  bindings: ModuleBindings,
  node: TSESTree.CallExpression,
): string | undefined {
  const method = importedFunction(context, node.callee, bindings);
  return method !== undefined && METHODS.has(method) && fateOf(context, node) === 'sent'
    ? `superagent.${method}()`
    : undefined;
}

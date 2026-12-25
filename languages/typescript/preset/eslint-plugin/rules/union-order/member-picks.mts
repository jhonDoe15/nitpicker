import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { typeServices, type Context } from '../security/security-values.mts';
import { isPresenceOnly, outermost } from '../type-lookups/lookup-sites.mts';
import { declarationsOf } from '../typed/typescript-views.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
import { picksAtMostOne } from './unique-members.mts';

const MEMBER_LIST_TYPES = new Set(['UnionType', 'IntersectionType', 'UnionOrIntersectionType']);
const PASS_THROUGH = new Set(['filter', 'map', 'flatMap', 'slice']);
const PICKS = new Set(['find', 'findLast']);
const FUNCTION_TYPES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.Program,
]);

export type Pick = { readonly node: TSESTree.Node; readonly form: string };

function isTypeScriptDeclared(fileName: string): boolean {
  return /[/\\]node_modules[/\\]typescript[/\\]/u.test(fileName);
}

export function isMemberList(context: Context, member: TSESTree.MemberExpression): boolean {
  const services = typeServices(context);
  if (services === undefined || !readsTypes(member)) {
    return false;
  }
  const checker = services.program.getTypeChecker();
  const type = checker.getNonNullableType(services.getTypeAtLocation(member.object));
  const symbol = type.getSymbol() ?? type.aliasSymbol;
  return (
    symbol !== undefined &&
    MEMBER_LIST_TYPES.has(symbol.name) &&
    declarationsOf(symbol).some((declaration) =>
      isTypeScriptDeclared(declaration.getSourceFile().fileName),
    )
  );
}

function readsTypes({ computed, property }: TSESTree.MemberExpression): boolean {
  return !computed && property.type === AST_NODE_TYPES.Identifier && property.name === 'types';
}

function calledMethod(
  node: TSESTree.Node,
): { name: string; call: TSESTree.CallExpression } | undefined {
  const member = outermost(node).parent;
  if (
    member?.type !== AST_NODE_TYPES.MemberExpression ||
    member.object !== outermost(node) ||
    member.computed ||
    member.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return callOfMember(member, member.property.name);
}

function callOfMember(member: TSESTree.MemberExpression, name: string) {
  const call = outermost(member).parent;
  return call?.type === AST_NODE_TYPES.CallExpression && call.callee === outermost(member)
    ? { name, call }
    : undefined;
}

function isEdgeIndex(node: TSESTree.Node | undefined): boolean {
  if (node?.type === AST_NODE_TYPES.Literal) {
    return node.value === 0;
  }
  return (
    node?.type === AST_NODE_TYPES.UnaryExpression &&
    node.operator === '-' &&
    node.argument.type === AST_NODE_TYPES.Literal &&
    node.argument.value === 1
  );
}

function builtFromEntries(call: TSESTree.CallExpression): string | undefined {
  const value = outermost(call);
  const { parent } = value;
  if (parent?.type === AST_NODE_TYPES.NewExpression && parent.arguments[0] === value) {
    return parent.callee.type === AST_NODE_TYPES.Identifier && parent.callee.name === 'Map'
      ? '`new Map(...)` over `.types.flatMap(...)`'
      : undefined;
  }
  return passedToFromEntries(value)
    ? '`Object.fromEntries(...)` over `.types.flatMap(...)`'
    : undefined;
}

function passedToFromEntries(value: TSESTree.Node): boolean {
  const { parent } = value;
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === value &&
    isFromEntries(parent.callee)
  );
}

function isFromEntries(callee: TSESTree.Expression): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'Object' &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'fromEntries'
  );
}

function syntaxPick(value: TSESTree.Node): Pick | undefined {
  const { parent } = value;
  if (
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === value &&
    parent.computed &&
    isEdgeIndex(parent.property)
  ) {
    return isPresenceOnly(parent) ? undefined : { node: parent, form: '`.types[0]`' };
  }
  return destructuringPick(value);
}

function destructuringPick(value: TSESTree.Node): Pick | undefined {
  const { parent } = value;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === value &&
    parent.id.type === AST_NODE_TYPES.ArrayPattern
    ? { node: parent, form: 'Destructuring the first item of `.types`' }
    : undefined;
}

function methodPick(name: string, call: TSESTree.CallExpression): Pick | undefined {
  if (name === 'at' && isEdgeIndex(call.arguments[0])) {
    return isPresenceOnly(call) ? undefined : { node: call, form: '`.types.at(...)`' };
  }
  return PICKS.has(name) && !isPresenceOnly(call) && !picksAtMostOne(call.arguments[0])
    ? { node: call, form: `\`.types.${name}(...)\`` }
    : undefined;
}

type MethodCall = { readonly name: string; readonly call: TSESTree.CallExpression };

function passThroughCall(node: TSESTree.Node): MethodCall | undefined {
  const method = calledMethod(node);
  return method !== undefined && PASS_THROUGH.has(method.name) ? method : undefined;
}

function builtPick(calls: readonly MethodCall[]): Pick | undefined {
  const firstFlat = calls.findIndex((step) => step.name === 'flatMap');
  const built = (firstFlat === -1 ? [] : calls.slice(firstFlat))
    .map(({ call }) => ({ node: call, form: builtFromEntries(call) }))
    .find((candidate) => candidate.form !== undefined);
  return built?.form === undefined ? undefined : { node: built.node, form: built.form };
}

function pickOn(member: TSESTree.Node): Pick | undefined {
  const calls = chainOf<MethodCall>(passThroughCall(member), (step) => passThroughCall(step.call));
  const built = builtPick(calls);
  if (built !== undefined) {
    return built;
  }
  const last = calls.at(-1)?.call ?? member;
  const method = calledMethod(last);
  return method === undefined ? syntaxPick(outermost(last)) : methodPick(method.name, method.call);
}

function guardedSingleMember(context: Context, member: TSESTree.MemberExpression): boolean {
  const current = ancestorsOf(member).find((ancestor) => FUNCTION_TYPES.has(ancestor.type));
  const owner = context.sourceCode
    .getText(member.object)
    .replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&');
  const guard = new RegExp(`${owner}\\.types\\.length\\s*[!=]==?\\s*1\\b`, 'u');
  return guard.test(context.sourceCode.getText(current));
}

export function orderedPick(context: Context, member: TSESTree.MemberExpression): Pick | undefined {
  const pick = pickOn(member);
  return pick === undefined || guardedSingleMember(context, member) ? undefined : pick;
}

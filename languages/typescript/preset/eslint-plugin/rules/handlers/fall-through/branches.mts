import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
import { isIdentifierNamed, nameOf } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import type { Answer } from './answers/answers.mts';
import { isAnsweredFlag, isOpenCheck, neededParts } from './answers/flags.mts';
import {
  bare,
  enclosingStatement,
  namedMember,
  parameterOf,
  subtree,
  type File,
} from './file-view.mts';

const HANDLER_PLACES = new Map<string | undefined, number>([
  ['catch', 0],
  ['then', 1],
]);
const GOES_ON = new Set<string>([
  AST_NODE_TYPES.ExpressionStatement,
  AST_NODE_TYPES.VariableDeclaration,
]);
const ORDINARY = new Set<string | undefined>(['locals', 'statusCode', 'getHeader']);

export type Kind = 'if' | 'catch' | 'callback';
export type Branch = {
  readonly kind: Kind;
  readonly node: TSESTree.Node;
  readonly arm: TSESTree.Node;
};
type Test = { readonly test: TSESTree.Node; readonly holds: boolean };
type Asked = 'nothing' | 'whether-open' | 'something';
const NOTHING: Asked = 'nothing';
const WHETHER_OPEN: Asked = 'whether-open';

function isInMarkup(node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.JSXIdentifier &&
    node.name === name &&
    node.parent.type === AST_NODE_TYPES.JSXNamespacedName
  );
}

function isOrdinary({ parent }: TSESTree.Node): boolean {
  return parent?.type === AST_NODE_TYPES.MemberExpression && ORDINARY.has(namedMember(parent));
}

function isOnlyCheck({ test, holds }: Test, mentioned: readonly TSESTree.Node[]): boolean {
  const parts = holds ? neededParts(test).map(({ flag }) => flag) : [test];
  return parts.every((part) => subtree(part).some((node) => mentioned.includes(node)));
}

function askedOf(file: File, { test, holds }: Test, { name, channel }: Answer): Asked {
  const nodes = subtree(test);
  const mentioned: readonly TSESTree.Node[] = nodes.filter(
    (node) => isIdentifierNamed(node, name) && parameterOf(file, node) !== undefined,
  );
  if (nodes.some((node) => isAnsweredFlag(file, node, name))) {
    return WHETHER_OPEN;
  }
  if (channel !== 'response') {
    return isOnlyCheck({ test, holds }, mentioned) ? WHETHER_OPEN : NOTHING;
  }
  if (nodes.some((node) => isOpenCheck(file, node))) {
    return WHETHER_OPEN;
  }
  const isSomething =
    mentioned.some((node) => !isOrdinary(node)) || nodes.some((node) => isInMarkup(node, name));
  return isSomething ? 'something' : NOTHING;
}

function handledCall(fn: TSESTree.Node | undefined): TSESTree.CallExpression | undefined {
  const call = fn?.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const place = HANDLER_PLACES.get(namedMember(call.callee));
  return place !== undefined && call.arguments[place] === fn ? call : undefined;
}

function afterFinally({ parent }: TSESTree.Node): TSESTree.Node | undefined {
  const call = namedMember(parent) === 'finally' ? parent?.parent : undefined;
  return call?.type === AST_NODE_TYPES.CallExpression ? call : undefined;
}

function waitingStatement(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const promise = chainEnd<TSESTree.Node>(call, afterFinally);
  const holder = ancestorsOf(promise).find(
    (parent) => parent.type === AST_NODE_TYPES.AwaitExpression || bare(parent) !== promise,
  );
  const statement =
    holder?.type === AST_NODE_TYPES.AwaitExpression ? enclosingStatement(holder) : undefined;
  return statement !== undefined && GOES_ON.has(statement.type) ? statement : undefined;
}

export function awaitedCatch(fn: TSESTree.Node | undefined): Branch | undefined {
  const call = handledCall(fn);
  const node = call && waitingStatement(call);
  return fn && node && { kind: 'callback', node, arm: fn };
}

function branchAt(file: File, link: TSESTree.Node, answer: Answer): Branch | 'none' | undefined {
  const { parent } = link;
  if (parent?.type === AST_NODE_TYPES.CatchClause) {
    return { kind: 'catch', node: parent.parent, arm: parent };
  }
  if (parent?.type !== AST_NODE_TYPES.IfStatement || parent.test === link) {
    return undefined;
  }
  const asked = askedOf(file, { test: parent.test, holds: parent.consequent === link }, answer);
  if (asked === WHETHER_OPEN) {
    return undefined;
  }
  return asked === NOTHING ? { kind: 'if', node: parent, arm: link } : 'none';
}

export function branchAround(file: File, node: TSESTree.Node, answer: Answer): Branch | undefined {
  const links = [node, ...ancestorsOf(node)];
  const end = links.findIndex((link) => isFunction(link));
  const found = links
    .slice(0, end)
    .flatMap((link) => branchAt(file, link, answer) ?? [])
    .at(0);
  return found === 'none' ? undefined : (found ?? awaitedCatch(links[end]));
}

function filledBy(holder: TSESTree.Node | undefined): TSESTree.Node | undefined {
  if (holder?.type === AST_NODE_TYPES.VariableDeclarator) {
    return holder.id;
  }
  return holder?.type === AST_NODE_TYPES.AssignmentExpression ? holder.left : undefined;
}

export function awaitedTarget({ arm }: Branch): TSESTree.Node | undefined {
  const awaited = ancestorsOf(arm).find(({ type }) => type === AST_NODE_TYPES.AwaitExpression);
  const holder = awaited && ancestorsOf(awaited).find((parent) => bare(parent) !== bare(awaited));
  const target = filledBy(holder);
  return nameOf(target) !== undefined || target?.type === AST_NODE_TYPES.MemberExpression
    ? target
    : undefined;
}

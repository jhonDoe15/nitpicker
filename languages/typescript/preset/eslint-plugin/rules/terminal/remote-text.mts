import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, stringValue } from '../analysis/constant-resolution.mts';
import { plainName } from '../encoding/plain-names.mts';
import { memberName, unwrapped, type Context } from '../security/security-values.mts';
import { chainEnd } from '../../../../../../shared/traversal.mts';
import { contains } from '../analysis/ancestry/ancestry.mts';

export type Taint = 'response' | 'body' | 'text';

const CLIENTS = new Set(['axios', 'got', 'ky', 'needle', 'superagent']);
const BODY_PROPERTIES = new Set(['data', 'body']);
const READERS = new Set(['json', 'text']);
const SOCKET_NAME =
  /^(?:ws|wss|socket|websocket|webSocket|hot|channel|ipc|connection|conn)$|Socket$/u;
const LIFECYCLE_EVENTS = new Set([
  'open',
  'close',
  'error',
  'connect',
  'connection',
  'disconnect',
  'listening',
]);
const MAX_DEPTH = 5;
const RESPONSE = 'response';

type Step = (inner: Taint | undefined) => Taint | undefined;
type Link =
  { readonly result: Taint | undefined } | { readonly next: TSESTree.Node; readonly apply: Step };
type Definition = { readonly name: TSESTree.Node; readonly node: TSESTree.Node };

function awaitedValue(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.AwaitExpression ? unwrapped(node.argument) : undefined;
}

function peel(node: TSESTree.Node): TSESTree.Node {
  return chainEnd(unwrapped(node), awaitedValue);
}

function isMessageEvent(event: TSESTree.Node | undefined): boolean {
  return !LIFECYCLE_EVENTS.has(String(stringValue(event)));
}

function isSocketOn(node: TSESTree.Node): boolean {
  const callee = unwrapped(node);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee) === 'on' &&
    SOCKET_NAME.test(String(plainName(callee.object)))
  );
}

function isSocketCallback(fn: TSESTree.Node): boolean {
  const call = fn.parent;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[1] === fn &&
    isMessageEvent(call.arguments[0]) &&
    isSocketOn(call.callee)
  );
}

function readerTaint(reader: string, inner: Taint | undefined): Taint | undefined {
  if (inner !== RESPONSE) {
    return undefined;
  }
  return reader === 'text' ? 'text' : 'body';
}

function bareCallTaint(name: string): Taint | undefined {
  return name === 'fetch' || CLIENTS.has(name) ? RESPONSE : undefined;
}

function methodLink(callee: TSESTree.MemberExpression): Link {
  const owner = String(plainName(callee.object));
  if (callee.object.type === AST_NODE_TYPES.Identifier && CLIENTS.has(owner)) {
    return { result: RESPONSE };
  }
  const reader = String(memberName(callee));
  return READERS.has(reader)
    ? { next: callee.object, apply: (inner) => readerTaint(reader, inner) }
    : { result: undefined };
}

function callLink(call: TSESTree.CallExpression): Link {
  const callee = unwrapped(call.callee);
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return { result: bareCallTaint(callee.name) };
  }
  return callee.type === AST_NODE_TYPES.MemberExpression
    ? methodLink(callee)
    : { result: undefined };
}

function memberLink(member: TSESTree.MemberExpression): Link {
  return {
    next: member.object,
    apply: (owner) =>
      owner === 'body' || (owner === RESPONSE && BODY_PROPERTIES.has(String(memberName(member))))
        ? 'body'
        : undefined,
  };
}

function propertyKey(name: TSESTree.Node): string {
  return String(
    name.parent?.type === AST_NODE_TYPES.Property ? plainName(name.parent.key) : undefined,
  );
}

function destructuredTaint(
  source: Taint | undefined,
  declarator: TSESTree.VariableDeclarator,
  name: TSESTree.Node,
): Taint | undefined {
  if (declarator.id.type === AST_NODE_TYPES.Identifier) {
    return source;
  }
  if (source === 'body') {
    return 'text';
  }
  return source === RESPONSE && BODY_PROPERTIES.has(propertyKey(name)) ? 'body' : undefined;
}

function firstParameter(node: TSESTree.Node): TSESTree.Parameter | undefined {
  return node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionExpression
    ? node.params.at(0)
    : undefined;
}

function parameterTaint(node: TSESTree.Node, name: TSESTree.Node): Taint | undefined {
  const first = firstParameter(node);
  if (first === undefined || !contains(first, name) || !isSocketCallback(node)) {
    return undefined;
  }
  return name.parent?.type === AST_NODE_TYPES.Property ? 'text' : 'body';
}

function declaredLink({ name, node }: Definition): Link {
  if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
    return { next: node.init, apply: (source) => destructuredTaint(source, node, name) };
  }
  return { result: parameterTaint(node, name) };
}

function linkOf(context: Context, node: TSESTree.Node): Link {
  const plain = peel(node);
  if (plain.type === AST_NODE_TYPES.CallExpression) {
    return callLink(plain);
  }
  if (plain.type === AST_NODE_TYPES.MemberExpression) {
    return memberLink(plain);
  }
  if (plain.type !== AST_NODE_TYPES.Identifier) {
    return { result: undefined };
  }
  const variable = findVariable(context, plain, plain.name);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : undefined;
  return definition === undefined ? { result: undefined } : declaredLink(definition);
}

function applyAll(steps: readonly Step[], base: Taint | undefined): Taint | undefined {
  return steps.reduceRight((value, apply) => apply(value), base);
}

export function taintOf(context: Context, node: TSESTree.Node): Taint | undefined {
  const steps: Step[] = [];
  const pending: TSESTree.Node[] = [node];
  for (const [depth, current] of pending.entries()) {
    if (depth > MAX_DEPTH) {
      return applyAll(steps, undefined);
    }
    const link = linkOf(context, current);
    if ('result' in link) {
      return applyAll(steps, link.result);
    }
    steps.push(link.apply);
    pending.push(link.next);
  }
  return applyAll(steps, undefined);
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../analysis/constant-resolution.mts';
import type { Context } from '../security/security-values.mts';
import { methodCall, REGEX_USERS, regexOf, type Method } from './header-forms.mts';
import {
  type Finding,
  initOf,
  nameOf,
  originOf,
  requestLike,
  unwrap,
} from './origins/http-origins.mts';

type Lookup = { readonly table: TSESTree.Node; readonly key: TSESTree.Node | undefined };

const MIME_TABLE = /mime|content.?type/i;
const COOKIE_PREFIX = /^__(?:Host|Secure)-/;
const LOWERING = new Set(['toLowerCase', 'toUpperCase', 'toLocaleLowerCase', 'toLocaleUpperCase']);

function incomingHeaders(context: Context, node: TSESTree.Node): boolean {
  const target = unwrap(node);
  const init = target.type === AST_NODE_TYPES.Identifier ? initOf(context, target) : target;
  return (
    init?.type === AST_NODE_TYPES.MemberExpression &&
    !init.computed &&
    nameOf(init) === 'headers' &&
    requestLike(context, init.object)
  );
}

function exactName(node: TSESTree.Node): {
  readonly owner: TSESTree.Node | undefined;
  readonly name: string | undefined;
} {
  if (node.type === AST_NODE_TYPES.MemberExpression && node.computed) {
    return { owner: node.object, name: stringValue(node.property) };
  }
  if (node.type === AST_NODE_TYPES.BinaryExpression && node.operator === 'in') {
    return { owner: node.right, name: stringValue(node.left) };
  }
  return { owner: undefined, name: undefined };
}

export function nameLookup(context: Context, node: TSESTree.Node): Finding | undefined {
  const { owner, name } = exactName(node);
  if (
    name === undefined ||
    owner === undefined ||
    !/[A-Z]/.test(name) ||
    !incomingHeaders(context, owner)
  ) {
    return undefined;
  }
  return { node, messageId: 'nameCase', data: { name, lower: name.toLowerCase() } };
}

function isLowered(receiver: TSESTree.Node | undefined): boolean {
  const target = unwrap(receiver);
  return (
    target?.type === AST_NODE_TYPES.CallExpression && LOWERING.has(String(methodCall(target)?.name))
  );
}

function startsWithPrefix(method: Method, argument: TSESTree.Node | undefined): boolean {
  const text = stringValue(unwrap(argument));
  return (
    method.name === 'startsWith' &&
    text !== undefined &&
    COOKIE_PREFIX.test(text) &&
    !isLowered(method.receiver)
  );
}

function matchesPrefix(method: Method): boolean {
  const regex = regexOf(method.receiver);
  return (
    REGEX_USERS.has(method.name) &&
    regex !== undefined &&
    !regex.flags.includes('i') &&
    /^\^__\(?(?:\?:)?(?:Host|Secure)/.test(regex.pattern)
  );
}

export function cookiePrefix(call: TSESTree.CallExpression): Finding | undefined {
  const method = methodCall(call);
  return method !== undefined &&
    (startsWithPrefix(method, call.arguments[0]) || matchesPrefix(method))
    ? { node: call, messageId: 'cookiePrefix' }
    : undefined;
}

function tableLookup(node: TSESTree.Node): Lookup | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression && node.computed) {
    return { table: node.object, key: node.property };
  }
  const method = node.type === AST_NODE_TYPES.CallExpression ? methodCall(node) : undefined;
  return node.type === AST_NODE_TYPES.CallExpression &&
    method !== undefined &&
    ['get', 'has'].includes(method.name)
    ? { table: method.receiver, key: node.arguments[0] }
    : undefined;
}

export function extensionLookup(context: Context, node: TSESTree.Node): Finding | undefined {
  const lookup = tableLookup(node);
  const isTable = lookup !== undefined && MIME_TABLE.test(nameOf(lookup.table) ?? '');
  return isTable && originOf(context, lookup.key)?.kind === 'extension'
    ? { node, messageId: 'extensionCase' }
    : undefined;
}

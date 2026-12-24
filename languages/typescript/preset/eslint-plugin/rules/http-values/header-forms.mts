import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../analysis/constant-resolution.mts';
import type { Context } from '../security/security-values.mts';
import {
  type Finding,
  type Origin,
  initOf,
  isCaseInsensitiveValue,
  requestLike,
  isStructuredValue,
  nameOf,
  originOf,
  unwrap,
} from './origins/http-origins.mts';

type MaybeNode = TSESTree.Node | undefined;
type HeaderOrigin = Origin & { readonly kind: 'header' };
type Method = { readonly name: string; readonly receiver: TSESTree.Node };
type Lookup = { readonly table: TSESTree.Node; readonly key: MaybeNode };

const EQUALITY = new Set(['===', '!==', '==', '!=']);
const PREFIX_METHODS = new Set(['startsWith', 'endsWith', 'includes', 'indexOf']);
const LOOKUP_METHODS = new Set(['has', 'get', 'includes', 'indexOf']);
const REGEX_USERS = new Set(['test', 'exec']);
const REGEX_ARGUMENT_USERS = new Set(['match', 'matchAll', 'search']);
const MIME_TABLE = /mime|content.?type/i;
const COOKIE_PREFIX = /^__(?:Host|Secure)-/;
const HAS_LETTER = /[a-z]/i;
const SEPARATORS = /^[\s,;]+$/;
const LOWERING = new Set(['toLowerCase', 'toUpperCase', 'toLocaleLowerCase', 'toLocaleUpperCase']);

function hasLetters(node: MaybeNode): boolean {
  return HAS_LETTER.test(stringValue(unwrap(node)) ?? '');
}

function regexOf(
  node: MaybeNode,
): { readonly pattern: string; readonly flags: string } | undefined {
  const target = unwrap(node);
  return target?.type === AST_NODE_TYPES.Literal && 'regex' in target ? target.regex : undefined;
}

function isRegex(node: MaybeNode): boolean {
  return regexOf(node) !== undefined;
}

function methodCall(call: TSESTree.CallExpression): Method | undefined {
  const callee = unwrap(call.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed
    ? { name: nameOf(callee) ?? '', receiver: callee.object }
    : undefined;
}

function separatorsOnly(node: MaybeNode): boolean {
  const text = stringValue(unwrap(node));
  const regex = regexOf(node)?.pattern;
  return (
    (text !== undefined && text !== '' && SEPARATORS.test(text)) ||
    (regex !== undefined && /[,;]/.test(regex))
  );
}

function regexSplits(pattern: string): boolean {
  return /[,;]|q\s*=|charset|boundary/i.test(pattern);
}

const LIST_HEADERS = new Set(['vary', 'connection', 'accept-encoding']);

function toleratesSpaces(origin: HeaderOrigin, pattern: string, flags: string): boolean {
  return (
    flags.includes('i') &&
    LIST_HEADERS.has(origin.header) &&
    pattern.includes(String.raw`\s*`) &&
    !/;|q\s*=|charset|boundary/i.test(pattern)
  );
}

function isNumericLimit(limit: MaybeNode): boolean {
  return (
    limit === undefined ||
    (limit.type === AST_NODE_TYPES.Literal && typeof limit.value === 'number')
  );
}

function isFirstPartRead(call: TSESTree.CallExpression, header: string): boolean {
  const [separator, limit] = call.arguments;
  const parent = call.parent;
  return (
    header === 'content-type' &&
    stringValue(unwrap(separator)) === ';' &&
    isNumericLimit(limit) &&
    parent.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === call &&
    parent.computed &&
    parent.property.type === AST_NODE_TYPES.Literal &&
    parent.property.value === 0
  );
}

function headerOf(context: Context, node: MaybeNode): HeaderOrigin | undefined {
  const origin = originOf(context, node);
  return origin?.kind === 'header' ? origin : undefined;
}

type SplitForm = {
  readonly splitting: boolean;
  readonly regexReceiver: boolean;
  readonly regex: ReturnType<typeof regexOf>;
};

function isTolerated(
  call: TSESTree.CallExpression,
  origin: HeaderOrigin,
  form: SplitForm,
): boolean {
  const { splitting, regexReceiver, regex } = form;
  if (splitting && isFirstPartRead(call, origin.header)) {
    return true;
  }
  return (
    regexReceiver && regex !== undefined && toleratesSpaces(origin, regex.pattern, regex.flags)
  );
}

function splitsOnSeparators(
  name: string,
  argument: TSESTree.CallExpressionArgument | undefined,
): boolean {
  return name === 'split' && argument !== undefined && separatorsOnly(argument);
}

function splitForm(
  method: Method,
  call: TSESTree.CallExpression,
): SplitForm & { parsing: boolean } {
  const { name, receiver } = method;
  const [argument] = call.arguments;
  const regexReceiver = REGEX_USERS.has(name) && isRegex(receiver);
  const regexArgument = REGEX_ARGUMENT_USERS.has(name) && isRegex(argument);
  const splitting = splitsOnSeparators(name, argument);
  const regex = regexOf(regexReceiver ? receiver : argument);
  const matching = regexReceiver || regexArgument;
  const parsing = splitting || (matching && regexSplits(String(regex?.pattern)));
  return { splitting, regexReceiver, regex, parsing };
}

export function handSplit(context: Context, call: TSESTree.CallExpression): Finding | undefined {
  const method = methodCall(call);
  if (method === undefined) {
    return undefined;
  }
  const form = splitForm(method, call);
  const subject = form.regexReceiver ? call.arguments[0] : method.receiver;
  const origin = form.parsing ? headerOf(context, subject) : undefined;
  return isStructuredValue(origin) && !isTolerated(call, origin, form)
    ? { node: call, messageId: 'handSplit', data: { header: origin.header } }
    : undefined;
}

function isExactCase(regex: ReturnType<typeof regexOf>): boolean {
  return regex !== undefined && !regex.flags.includes('i');
}

function testedPattern(
  method: Method,
  argument: MaybeNode,
): { readonly value: MaybeNode } | undefined {
  const regex = regexOf(method.receiver);
  if (!REGEX_USERS.has(method.name) || regex === undefined || regex.flags.includes('i')) {
    return undefined;
  }
  return { value: HAS_LETTER.test(regex.pattern.replaceAll(/\\./g, '')) ? argument : undefined };
}

function looksUp(context: Context, method: Method, argument: MaybeNode): boolean {
  return (
    LOOKUP_METHODS.has(method.name) &&
    argument !== undefined &&
    headerOf(context, method.receiver) === undefined
  );
}

function valueUse(context: Context, call: TSESTree.CallExpression): MaybeNode {
  const method = methodCall(call);
  const [argument] = call.arguments;
  if (method === undefined) {
    return undefined;
  }
  if (PREFIX_METHODS.has(method.name) && hasLetters(argument)) {
    return method.receiver;
  }
  const tested = testedPattern(method, argument);
  if (tested !== undefined) {
    return tested.value;
  }
  if (REGEX_ARGUMENT_USERS.has(method.name) && isExactCase(regexOf(argument))) {
    return method.receiver;
  }
  return looksUp(context, method, argument) ? argument : undefined;
}

function reportValue(
  context: Context,
  node: TSESTree.Node,
  subject: MaybeNode,
): Finding | undefined {
  const origin = subject === undefined ? undefined : originOf(context, subject);
  return isCaseInsensitiveValue(origin)
    ? { node, messageId: 'valueCase', data: { header: origin.header } }
    : undefined;
}

function comparedValue(context: Context, node: TSESTree.BinaryExpression): Finding | undefined {
  if (node.operator === 'in') {
    return reportValue(context, node, node.left);
  }
  if (!EQUALITY.has(node.operator)) {
    return undefined;
  }
  const [subject, other] = hasLetters(node.right)
    ? [node.left, node.right]
    : [node.right, node.left];
  return hasLetters(other) ? reportValue(context, node, subject) : undefined;
}

function switchedValue(context: Context, node: TSESTree.SwitchStatement): Finding | undefined {
  const literal = node.cases.some((each) => each.test !== null && hasLetters(each.test));
  return literal ? reportValue(context, node, node.discriminant) : undefined;
}

export function valueComparison(context: Context, node: TSESTree.Node): Finding | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return reportValue(context, node, valueUse(context, node));
  }
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return comparedValue(context, node);
  }
  if (node.type === AST_NODE_TYPES.MemberExpression && node.computed) {
    return reportValue(context, node, node.property);
  }
  return node.type === AST_NODE_TYPES.SwitchStatement ? switchedValue(context, node) : undefined;
}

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
  readonly owner: MaybeNode;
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

function isLowered(receiver: MaybeNode): boolean {
  const target = unwrap(receiver);
  return (
    target?.type === AST_NODE_TYPES.CallExpression && LOWERING.has(String(methodCall(target)?.name))
  );
}

function startsWithPrefix(method: Method, argument: MaybeNode): boolean {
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

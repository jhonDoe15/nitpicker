import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../analysis/constant-resolution.mts';
import type { Context } from '../security/security-values.mts';
import {
  type Finding,
  type Origin,
  isCaseInsensitiveValue,
  isStructuredValue,
  nameOf,
  originOf,
  unwrap,
} from './origins/http-origins.mts';

type MaybeNode = TSESTree.Node | undefined;
type HeaderOrigin = Origin & { readonly kind: 'header' };
export type Method = { readonly name: string; readonly receiver: TSESTree.Node };

const EQUALITY = new Set(['===', '!==', '==', '!=']);
const PREFIX_METHODS = new Set(['startsWith', 'endsWith', 'includes', 'indexOf']);
const LOOKUP_METHODS = new Set(['has', 'get', 'includes', 'indexOf']);
export const REGEX_USERS: ReadonlySet<string> = new Set(['test', 'exec']);
const REGEX_ARGUMENT_USERS = new Set(['match', 'matchAll', 'search']);
const HAS_LETTER = /[a-z]/i;
const SEPARATORS = /^[\s,;]+$/;

function hasLetters(node: MaybeNode): boolean {
  return HAS_LETTER.test(stringValue(unwrap(node)) ?? '');
}

export function regexOf(
  node: MaybeNode,
): { readonly pattern: string; readonly flags: string } | undefined {
  const target = unwrap(node);
  return target?.type === AST_NODE_TYPES.Literal && 'regex' in target ? target.regex : undefined;
}

function isRegex(node: MaybeNode): boolean {
  return regexOf(node) !== undefined;
}

export function methodCall(call: TSESTree.CallExpression): Method | undefined {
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

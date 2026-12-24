import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant } from '../../../analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../../security/security-values.mts';
import { isEmptyValue } from '../built-clients.mts';
import { lastName } from '../../../security/last-name.mts';
import { describesFailure, isClientError, isStatus } from './failure-values.mts';
import { everyNode, namesReadBy } from './read-names.mts';

export type Failure = { readonly status: number | undefined; readonly text: RegExp | undefined };
export type Verdict = 'yes' | 'no' | undefined;
type Literal = number | string;

export const OVERLOADS: readonly Failure[] = [
  {
    status: 429,
    text: /rate[ _.?-]*limit|throttl|too[ _.?-]*many[ _.?-]*re|(?:^|[^0-9])429(?:[^0-9]|$)/iu,
  },
  { status: 500, text: /internal[ _-]?server|server[ _-]?error|5xx|(?:^|[^0-9])500(?:[^0-9]|$)/iu },
  { status: 502, text: /bad[ _-]?gateway|5xx|(?:^|[^0-9])502(?:[^0-9]|$)/iu },
  {
    status: 503,
    text: /service[ _-]?unavailable|overloaded|5xx|(?:^|[^0-9])503(?:[^0-9]|$)/iu,
  },
  { status: 504, text: /gateway[ _-]?time|5xx|(?:^|[^0-9])504(?:[^0-9]|$)/iu },
  { status: 529, text: /overloaded|5xx|(?:^|[^0-9])529(?:[^0-9]|$)/iu },
];
export const OTHER_FAILURE: Failure = { status: undefined, text: undefined };

const STATUS_NAME = /status|code/iu;
const NEGATED = /not|non|isnt|never/iu;
const BUILT_IN = /^(?:Syntax|Type|Range|Reference|URI|Eval|Aggregate)Error$/u;
const ANY_ERROR = new Set(['Error', 'Object']);
const SERVICE_ERROR = /^(?:API|OpenAI|Anthropic|\w*Service)(?:Error|Exception)$/u;
const SERVER_ERROR = 'InternalServerError';
const FIRST_SERVER_STATUS = 500;
const SERVICE_NAME = /API|Service|OpenAI|Anthropic/u;
const SEARCHES = new Set(['endsWith', 'has', 'includes', 'match', 'some', 'startsWith', 'test']);
const ALWAYS_THERE = new Set(['$metadata', 'error', 'message', 'name', 'response']);
const EQUALITIES = new Set(['==', '===', '!=', '!==']);
const FLIPPED = new Map([
  ['<', '>'],
  ['<=', '>='],
  ['>', '<'],
  ['>=', '<='],
]);
const MAX_NESTING = 3;

function verdict(holds: boolean): Verdict {
  return holds ? 'yes' : 'no';
}

function literalValue({ value, raw }: TSESTree.Literal): Literal[] {
  if (typeof value === 'number') {
    return [value];
  }
  return typeof value === 'boolean' || raw === 'null' ? [] : [raw];
}

function setItems(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.NewExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    node.callee.name === 'Set'
    ? node.arguments[0]
    : undefined;
}

function literalsOf(context: Context, node: TSESTree.Node | undefined, nesting = 0): Literal[] {
  const value = resolveConstant(context, unwrapped(node));
  if (value === undefined || nesting > MAX_NESTING) {
    return [];
  }
  if (value.type === AST_NODE_TYPES.Literal) {
    return literalValue(value);
  }
  if (value.type === AST_NODE_TYPES.TemplateLiteral) {
    return value.expressions.length === 0 ? value.quasis.map((quasi) => quasi.value.raw) : [];
  }
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return value.elements.flatMap((element) =>
      element === null ? [] : literalsOf(context, element, nesting + 1),
    );
  }
  return literalsOf(context, setItems(value), nesting + 1);
}

function matches(literal: Literal, failure: Failure): boolean {
  return typeof literal === 'number'
    ? literal === failure.status
    : failure.text?.test(literal) === true;
}

export function namedVerdict(node: TSESTree.Node, failure: Failure): Verdict {
  const name = lastName(node);
  if (name === undefined || NEGATED.test(name) || !OVERLOADS.some(({ text }) => text?.test(name))) {
    return undefined;
  }
  return verdict(failure.text?.test(name) === true);
}

function instanceVerdict(
  context: Context,
  node: TSESTree.BinaryExpression,
  failure: Failure,
): Verdict {
  const name = String(lastName(node.right));
  if (ANY_ERROR.has(name)) {
    return 'yes';
  }
  if (BUILT_IN.test(name)) {
    return 'no';
  }
  if (!isClientError(context, node.right)) {
    return undefined;
  }
  if (name === SERVER_ERROR) {
    return verdict(failure.status !== undefined && failure.status >= FIRST_SERVER_STATUS);
  }
  return SERVICE_ERROR.test(name)
    ? verdict(failure.status !== undefined)
    : verdict(failure.text?.test(name) === true);
}

function isFamiliar(literal: Literal): boolean {
  return OVERLOADS.some((failure) => matches(literal, failure));
}

function literalMatch(
  context: Context,
  { value, literals }: { value: TSESTree.Node; literals: readonly Literal[] },
  failure: Failure,
): Verdict {
  const isRead = literals.every((literal) =>
    typeof literal === 'number'
      ? isStatus(context, value)
      : isFamiliar(literal) ||
        (!SERVICE_NAME.test(literal) &&
          !literal.startsWith('/') &&
          describesFailure(context, value)),
  );
  return isRead && literals.length > 0
    ? verdict(literals.some((literal) => matches(literal, failure)))
    : undefined;
}

export function equals(
  context: Context,
  { value, literal }: { value: TSESTree.Node; literal: TSESTree.Node },
  failure: Failure,
): Verdict {
  if (isEmptyValue(literal)) {
    return 'no';
  }
  const literals = literalsOf(context, literal);
  if (value.type === AST_NODE_TYPES.UnaryExpression && value.operator === 'typeof') {
    const type = literal.type === AST_NODE_TYPES.Literal ? literal.value : undefined;
    return verdict(type === 'object' || (type === 'number' && failure.status !== undefined));
  }
  return literalMatch(context, { value, literals }, failure);
}

function compares(status: number | undefined, operator: string, limit: number): boolean {
  if (status === undefined) {
    return false;
  }
  if (operator === '<') {
    return status < limit;
  }
  if (operator === '<=') {
    return status <= limit;
  }
  return operator === '>' ? status > limit : status >= limit;
}

function orderVerdict(
  context: Context,
  node: TSESTree.BinaryExpression,
  failure: Failure,
): Verdict {
  const [limit] = literalsOf(context, node.right);
  if (typeof limit === 'number' && isStatus(context, node.left)) {
    return verdict(compares(failure.status, node.operator, limit));
  }
  const [flipped] = literalsOf(context, node.left);
  return typeof flipped === 'number' && isStatus(context, node.right)
    ? verdict(compares(failure.status, String(FLIPPED.get(node.operator)), flipped))
    : undefined;
}

export function comparisonVerdict(
  context: Context,
  node: TSESTree.BinaryExpression,
  failure: Failure,
): Verdict {
  if (node.operator === 'in') {
    return 'yes';
  }
  if (node.operator === 'instanceof') {
    return instanceVerdict(context, node, failure);
  }
  if (FLIPPED.has(node.operator)) {
    return orderVerdict(context, node, failure);
  }
  if (!EQUALITIES.has(node.operator)) {
    return undefined;
  }
  const equal =
    equals(context, { value: node.left, literal: node.right }, failure) ??
    equals(context, { value: node.right, literal: node.left }, failure);
  return equal === undefined
    ? undefined
    : verdict((equal === 'yes') !== node.operator.startsWith('!'));
}

export function searchVerdict(
  context: Context,
  node: TSESTree.CallExpression,
  failure: Failure,
): Verdict {
  const callee = unwrapped(node.callee);
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    !SEARCHES.has(String(memberName(callee)))
  ) {
    return namedVerdict(callee, failure);
  }
  const sides = [callee.object, ...node.arguments];
  const literals = sides.flatMap((each) => literalsOf(context, each));
  const read = sides.find((each) => literalsOf(context, each).length === 0);
  if (literals.length === 0 || read === undefined) {
    return namedVerdict(callee.object, failure);
  }
  return literalMatch(context, { value: read, literals }, failure);
}

export function presenceVerdict(node: TSESTree.Node, failure: Failure): Verdict {
  const name = String(lastName(node));
  if (ALWAYS_THERE.has(name)) {
    return 'yes';
  }
  return STATUS_NAME.test(name)
    ? verdict(failure.status !== undefined)
    : namedVerdict(node, failure);
}

const WAITS = /conflict|in[ _-]?use|not[ _-]?found|cancell?ed|dependency/iu;

export function waitsForResource(context: Context, roots: readonly TSESTree.Node[]): boolean {
  const constants = roots
    .flatMap((root) => namesReadBy(context, root))
    .map((name) => resolveConstant(context, name));
  return [...roots, ...constants].some((root) =>
    everyNode(context, root).some(
      (node) =>
        (node.type === AST_NODE_TYPES.Literal && WAITS.test(node.raw)) ||
        (node.type === AST_NODE_TYPES.Identifier && WAITS.test(node.name)),
    ),
  );
}

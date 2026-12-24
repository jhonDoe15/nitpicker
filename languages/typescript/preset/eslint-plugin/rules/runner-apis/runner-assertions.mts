import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../typed/node-views.mts';
import { isExpectCall, memberName } from '../analysis/test-code-analysis.mts';

const PARTIAL_OUTPUT = 'partialOutput';
const PARTIAL_MATCHER = 'partialMatcher';

export type AssertionVerdict = typeof PARTIAL_OUTPUT | typeof PARTIAL_MATCHER | undefined;
type Argument = TSESTree.CallExpressionArgument | undefined;
type IsArray = (node: TSESTree.Node | undefined) => boolean;

const ASSERT_NAMESPACE = 'assert';
const TRUTHY_ASSERTIONS = new Set(['ok', 'isTrue']);
const ASSERT_PARTIAL_OUTPUT = new Set(['deepInclude', 'deepNestedInclude', 'deepOwnInclude']);
const ASSERT_PARTIAL_MATCHERS = new Set([
  'partialDeepStrictEqual',
  'containSubset',
  'includeMembers',
  'includeDeepMembers',
  'includeOrderedMembers',
  'includeDeepOrderedMembers',
]);
const CHAI_INCLUDES = new Set(['include', 'includes', 'contain', 'contains']);
const CHAI_PARTIAL_MATCHERS = new Set(['containSubset']);
const PATTERN_TOKEN = /\\[\s\S]|[\s\S]/gu;

export function isTextArgument(node: TSESTree.Node | undefined): boolean {
  return (
    (node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'string') ||
    node?.type === AST_NODE_TYPES.TemplateLiteral
  );
}

function classDepthAfter(token: string, depth: number, nested: boolean): number {
  if (token === '[') {
    return depth === 0 || nested ? depth + 1 : depth;
  }
  return token === ']' ? Math.max(0, depth - 1) : depth;
}

function alternativesOf({ pattern, flags }: TSESTree.RegExpLiteral['regex']): string[][] {
  let current: string[] = [];
  const alternatives = [current];
  let depth = 0;
  let classDepth = 0;
  for (const token of pattern.match(PATTERN_TOKEN) ?? []) {
    if (token === '|' && depth === 0 && classDepth === 0) {
      current = [];
      alternatives.push(current);
    } else {
      depth += classDepth === 0 ? Number(token === '(') - Number(token === ')') : 0;
      classDepth = classDepthAfter(token, classDepth, flags.includes('v'));
      current.push(token);
    }
  }
  return alternatives;
}

function isAnchoredPattern(node: TSESTree.RegExpLiteral): boolean {
  return (
    !node.regex.flags.includes('m') &&
    alternativesOf(node.regex).every((tokens) => tokens[0] === '^' && tokens.at(-1) === '$')
  );
}

function isFragmentPattern(node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Literal && 'regex' in node && !isAnchoredPattern(node);
}

export function isFragmentMatch(argument: TSESTree.Node | undefined): boolean {
  return isFragmentPattern(argument) || isTextArgument(argument);
}

function isAssertNamespace(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Identifier && node.name === ASSERT_NAMESPACE) ||
    memberName(node) === ASSERT_NAMESPACE
  );
}

function assertMethod(callee: TSESTree.Node): string {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === ASSERT_NAMESPACE ? 'ok' : '';
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && isAssertNamespace(callee.object)
    ? (memberName(callee) ?? '')
    : '';
}

function isIncludesCall(node: Argument, isArray: IsArray): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(node.callee) === 'includes' &&
    isTextArgument(node.arguments[0]) &&
    !isArray(node.callee.object)
  );
}

function textVerdict(node: Argument): AssertionVerdict {
  return isTextArgument(node) ? PARTIAL_OUTPUT : undefined;
}

function includedValueVerdict(
  subject: Argument,
  expected: Argument,
  isArray: IsArray,
): AssertionVerdict {
  if (expected?.type === AST_NODE_TYPES.ObjectExpression) {
    return PARTIAL_MATCHER;
  }
  return isArray(subject) ? undefined : textVerdict(expected);
}

function assertVerdict(node: TSESTree.CallExpression, isArray: IsArray): AssertionVerdict {
  const method = assertMethod(node.callee);
  const [actual, expected] = node.arguments;
  if (TRUTHY_ASSERTIONS.has(method) && isIncludesCall(actual, isArray)) {
    return PARTIAL_OUTPUT;
  }
  if (method === 'include') {
    return includedValueVerdict(actual, expected, isArray);
  }
  if (method === 'match') {
    return isFragmentPattern(expected) ? PARTIAL_OUTPUT : undefined;
  }
  if (ASSERT_PARTIAL_OUTPUT.has(method)) {
    return PARTIAL_OUTPUT;
  }
  return ASSERT_PARTIAL_MATCHERS.has(method) ? PARTIAL_MATCHER : undefined;
}

function chaiLinks(callee: TSESTree.MemberExpression): TSESTree.Node[] {
  return chainOf<TSESTree.Node>(callee.object, (link) =>
    link.type === AST_NODE_TYPES.MemberExpression ? link.object : undefined,
  );
}

function chaiCollectionVerdict(
  method: string,
  links: readonly (string | undefined)[],
): AssertionVerdict {
  if (method === 'members' && links.some((link) => link !== undefined && CHAI_INCLUDES.has(link))) {
    return PARTIAL_MATCHER;
  }
  return CHAI_PARTIAL_MATCHERS.has(method) ? PARTIAL_MATCHER : undefined;
}

function chaiMethodVerdict(
  node: TSESTree.CallExpression,
  links: readonly (string | undefined)[],
  isCollection: boolean,
): AssertionVerdict {
  const method = String(memberName(node.callee));
  if (CHAI_INCLUDES.has(method)) {
    return links.includes('deep')
      ? PARTIAL_OUTPUT
      : includedValueVerdict(undefined, node.arguments[0], () => isCollection);
  }
  if (method === 'string') {
    return textVerdict(node.arguments[0]);
  }
  if (method === 'match' || method === 'matches') {
    return isFragmentPattern(node.arguments[0]) ? PARTIAL_OUTPUT : undefined;
  }
  return chaiCollectionVerdict(method, links);
}

function chaiVerdict(
  node: TSESTree.CallExpression,
  callee: TSESTree.MemberExpression,
  isArray: IsArray,
): AssertionVerdict {
  const chain = chaiLinks(callee);
  const root = chain.at(-1);
  if (!isExpectCall(root)) {
    return undefined;
  }
  const links = chain.map((link) => memberName(link));
  const subject = root?.type === AST_NODE_TYPES.CallExpression ? root.arguments[0] : undefined;
  return links.includes('not') ? undefined : chaiMethodVerdict(node, links, isArray(subject));
}

export function runnerAssertionVerdict(
  node: TSESTree.CallExpression,
  isArray: IsArray,
): AssertionVerdict {
  const { callee } = node;
  return callee.type === AST_NODE_TYPES.MemberExpression && !isAssertNamespace(callee.object)
    ? chaiVerdict(node, callee, isArray)
    : assertVerdict(node, isArray);
}

import type TypeScript from 'typescript';
import { followedHelpers } from '../../../../shared/conventions/detect.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { chainEnd } from '../../../../shared/traversal.mts';
import { descendants, parsedSource } from '../typed/measure-views.mts';

type Ts = typeof TypeScript;
type Node = TypeScript.Node;
type Callback = TypeScript.ArrowFunction | TypeScript.FunctionExpression;

const TEST_ROOTS = new Set(['it', 'test']);
const TEST_MODIFIERS = new Set([
  'only',
  'skip',
  'concurrent',
  'sequential',
  'each',
  'for',
  'fails',
  'todo',
  'runIf',
  'skipIf',
]);
const DEFAULT_ASSERTION_FUNCTIONS = ['expect', 'assert', 'expectTypeOf', 'assertType'];

export const ASSERTION_HELPERS_CONVENTION = {
  id: 'typescript.assertionHelpers',
  label: 'Assertion helpers',
  kind: 'names',
  fallback: [],
  minFiles: 3,
  files: ['**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
  scope: 'test-code',
  sampleLimit: 1000,
  measure: assertionHelperEvidence,
  choose: followedHelpers,
};

export function assertionFunctionNames(conventions: object = {}): string[] {
  return [
    ...DEFAULT_ASSERTION_FUNCTIONS,
    ...textsOf(fieldOf(conventions, ASSERTION_HELPERS_CONVENTION.id)),
  ];
}

function accessedExpression(ts: Ts, node: Node): Node | undefined {
  return ts.isCallExpression(node) ||
    ts.isPropertyAccessExpression(node) ||
    ts.isElementAccessExpression(node)
    ? node.expression
    : undefined;
}

function rootName(ts: Ts, expression: Node): string | undefined {
  const root = chainEnd(expression, (node) => accessedExpression(ts, node));
  return ts.isIdentifier(root) ? root.text : undefined;
}

function headLink(ts: Ts, node: Node): Node | undefined {
  if (ts.isCallExpression(node)) {
    return node.expression;
  }
  if (ts.isTaggedTemplateExpression(node)) {
    return node.tag;
  }
  return ts.isPropertyAccessExpression(node) && TEST_MODIFIERS.has(node.name.text)
    ? node.expression
    : undefined;
}

function isTestHead(ts: Ts, expression: Node): boolean {
  const root = chainEnd(expression, (node) => headLink(ts, node));
  return ts.isIdentifier(root) && TEST_ROOTS.has(root.text);
}

function isFunction(ts: Ts, node: Node | undefined): node is Callback {
  return node !== undefined && (ts.isArrowFunction(node) || ts.isFunctionExpression(node));
}

function testCallbacks(ts: Ts, nodes: Node[]): Callback[] {
  return nodes.flatMap((node) =>
    ts.isCallExpression(node) && isTestHead(ts, node.expression)
      ? node.arguments.filter((argument) => isFunction(ts, argument))
      : [],
  );
}

function assertsInside(ts: Ts, root: Node, { throwing }: { readonly throwing: boolean }): boolean {
  return descendants(ts, root).some(
    (node) =>
      (ts.isCallExpression(node) &&
        DEFAULT_ASSERTION_FUNCTIONS.includes(rootName(ts, node.expression) ?? '')) ||
      (throwing && ts.isThrowStatement(node)),
  );
}

type Declared = { name: string; body: Node };

function named(name: string, body: Node | undefined): Declared | undefined {
  return body === undefined || name === '' ? undefined : { name, body };
}

function declaration(ts: Ts, node: Node): Declared | undefined {
  if (ts.isFunctionDeclaration(node) && node.name !== undefined) {
    return named(node.name.text, node.body);
  }
  if (
    ts.isVariableDeclaration(node) &&
    ts.isIdentifier(node.name) &&
    isFunction(ts, node.initializer)
  ) {
    return named(node.name.text, node.initializer.body);
  }
  return undefined;
}

function definedAssertions(ts: Ts, nodes: Node[]): string[] {
  return nodes.flatMap((node) => {
    const declared = declaration(ts, node);
    return declared !== undefined && assertsInside(ts, declared.body, { throwing: true })
      ? [declared.name]
      : [];
  });
}

function wrappedExpression(ts: Ts, node: Node): Node | undefined {
  return ts.isAwaitExpression(node) ||
    ts.isParenthesizedExpression(node) ||
    ts.isNonNullExpression(node)
    ? node.expression
    : undefined;
}

function unwrapped(ts: Ts, expression: Node): Node {
  return chainEnd(expression, (node) => wrappedExpression(ts, node));
}

function terminalExpression(ts: Ts, callback: Callback): Node | undefined {
  const { body } = callback;
  if (!ts.isBlock(body)) {
    return body;
  }
  const last = body.statements.at(-1);
  const isTerminal =
    last !== undefined && (ts.isExpressionStatement(last) || ts.isReturnStatement(last));
  return isTerminal ? last.expression : undefined;
}

function terminalCalls(ts: Ts, nodes: Node[]): (string | undefined)[] {
  return testCallbacks(ts, nodes)
    .filter((callback) => !assertsInside(ts, callback.body, { throwing: false }))
    .map((callback) => terminalExpression(ts, callback))
    .filter((expression): expression is Node => expression !== undefined)
    .map((expression) => unwrapped(ts, expression))
    .filter((expression): expression is TypeScript.CallExpression =>
      ts.isCallExpression(expression),
    )
    .map((expression) => rootName(ts, expression.expression));
}

function assertionHelperEvidence(text: string, file: string): string[] {
  const { ts, source } = parsedSource(text, file);
  const nodes = descendants(ts, source);
  const used = terminalCalls(ts, nodes).filter((name) => name !== undefined);
  return [
    ...new Set(used.map((name) => `use:${name}`)),
    ...new Set(definedAssertions(ts, nodes).map((name) => `def:${name}`)),
  ];
}

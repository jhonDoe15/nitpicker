import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import {
  functionName,
  isCloseName,
  unwrapExpression,
  type FunctionNode,
} from '../scope/close-scopes.mts';

type Step =
  | TSESTree.Statement
  | { readonly type: AST_NODE_TYPES.ExpressionStatement; readonly expression: TSESTree.Expression };

const RELEASE_METHODS = new Set<string | undefined>([
  'close',
  'disconnect',
  'destroy',
  'end',
  'quit',
  'stop',
  'terminate',
  'unsubscribe',
  'dispose',
]);
const TEST_HOOKS = new Set<string | undefined>(['afterAll', 'afterEach', 'after']);
const SHUTDOWN_HOOKS = new Set<string | undefined>(['onClose', 'onShutdown', 'onExit']);
const SIGNALS = new Set<string | undefined>(['SIGTERM', 'SIGINT', 'SIGHUP', 'beforeExit']);
const RESET_VALUES = new Set<string>([
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.NewExpression,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ObjectExpression,
]);

function calleeName(callee: TSESTree.Node): string | undefined {
  return nameOf(callee.type === AST_NODE_TYPES.MemberExpression ? callee.property : callee);
}

const SIGNAL_LISTENERS = new Set<string | undefined>(['on', 'once']);

function isLiteralIn(node: TSESTree.Node | undefined, values: Set<string | undefined>): boolean {
  return (
    node?.type === AST_NODE_TYPES.Literal &&
    typeof node.value === 'string' &&
    values.has(node.value)
  );
}

function hookCallback(fn: FunctionNode): boolean {
  const call = fn.parent;
  if (call.type !== AST_NODE_TYPES.CallExpression || !call.arguments.some((each) => each === fn)) {
    return false;
  }
  const name = calleeName(call.callee);
  const [first] = call.arguments;
  return (
    TEST_HOOKS.has(name) ||
    SHUTDOWN_HOOKS.has(name) ||
    (name === 'addHook' && isLiteralIn(first, SHUTDOWN_HOOKS)) ||
    (SIGNAL_LISTENERS.has(name) && isLiteralIn(first, SIGNALS))
  );
}

export function isCleanupFunction(fn: FunctionNode): boolean {
  return isCloseName(functionName(fn)) || hookCallback(fn);
}

export { nearestFunction } from '../shared/scopes.mts';

export function releaseCall(expression: TSESTree.Node): TSESTree.CallExpression | undefined {
  const call = unwrapExpression(expression);
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const callee = unwrapExpression(call.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    RELEASE_METHODS.has(nameOf(callee.property))
    ? call
    : undefined;
}

function singleStatement(statement: TSESTree.Statement): TSESTree.Statement {
  if (statement.type !== AST_NODE_TYPES.BlockStatement) {
    return statement;
  }
  const [only, ...rest] = statement.body;
  return only !== undefined && rest.length === 0 ? only : statement;
}

const NESTING = [0, 1, 2, 3];

function innerStatement(statement: Step): Step | undefined {
  if (statement.type === AST_NODE_TYPES.IfStatement && statement.alternate === null) {
    return singleStatement(statement.consequent);
  }
  if (
    statement.type === AST_NODE_TYPES.ForOfStatement ||
    statement.type === AST_NODE_TYPES.ForInStatement
  ) {
    return singleStatement(statement.body);
  }
  if (statement.type === AST_NODE_TYPES.ReturnStatement && statement.argument !== null) {
    return { type: AST_NODE_TYPES.ExpressionStatement, expression: statement.argument };
  }
  return undefined;
}

function stepStatement(statement: TSESTree.Statement): Step {
  return NESTING.reduce<Step>((step) => innerStatement(step) ?? step, statement);
}

export function firstRelease(statement: TSESTree.Statement): TSESTree.CallExpression | undefined {
  const step = stepStatement(statement);
  if (step.type !== AST_NODE_TYPES.ExpressionStatement) {
    return undefined;
  }
  const { expression } = step;
  return releaseCall(
    expression.type === AST_NODE_TYPES.AwaitExpression ? expression.argument : expression,
  );
}

function isReset(expression: TSESTree.Node): boolean {
  if (expression.type === AST_NODE_TYPES.AssignmentExpression) {
    const { right } = expression;
    return (
      (right.type === AST_NODE_TYPES.Identifier && right.name === 'undefined') ||
      RESET_VALUES.has(right.type)
    );
  }
  const call = unwrapExpression(expression);
  return (
    call.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(call.callee.property) === 'clear'
  );
}

function resetTarget(expression: TSESTree.Node): TSESTree.Node | undefined {
  if (expression.type === AST_NODE_TYPES.AssignmentExpression) {
    return expression.left;
  }
  return expression.type === AST_NODE_TYPES.CallExpression ? expression.callee : undefined;
}

export function laterStep(
  sourceCode: SourceCode,
  original: TSESTree.Statement,
): string | undefined {
  const statement = stepStatement(original);
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return undefined;
  }
  const { expression } = statement;
  const target =
    expression.type === AST_NODE_TYPES.AwaitExpression ? expression.argument : expression;
  const call = releaseCall(target);
  if (call !== undefined) {
    return `${sourceCode.getText(call.callee)}()`;
  }
  return isReset(expression) ? sourceCode.getText(resetTarget(expression)) : undefined;
}

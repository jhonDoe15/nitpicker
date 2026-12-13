import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { depthFirst, isNode, objectChildren } from '../../typed/node-views.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { lastName, propertyName } from './catch-shapes.mts';

type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;

const FUNCTION_TYPES: ReadonlySet<string> = new Set([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const COMPARISONS = new Set(['===', '!==', '==', '!=', '<', '>', '<=', '>=', 'instanceof', 'in']);
const STATE_SETTER = /^set[A-Z]\w*$/u;
const FAILURE_STATE = /error|fail|invalid|warning|problem/iu;
const DISPATCH = 'dispatch';
const NOTIFIERS: ReadonlySet<string> = new Set([
  'toast',
  'notify',
  'showError',
  'addError',
  'reportError',
  'addToast',
  'showToast',
  'showNotification',
  'enqueueSnackbar',
]);

function isFunctionNode(node: TSESTree.Node): node is FunctionNode {
  return FUNCTION_TYPES.has(node.type);
}

function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  let current: TSESTree.Node | null | undefined = node.parent;
  while (current !== undefined && current !== null && !isFunctionNode(current)) {
    current = current.parent;
  }
  return current ?? undefined;
}

function isBooleanLiteral(node: TSESTree.Node | null): boolean {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'boolean';
}

function isBooleanValue(node: TSESTree.Node | null): boolean {
  const value = node === null ? undefined : unwrapOf(node, TYPE_WRAPPERS);
  if (value === undefined) {
    return false;
  }
  if (value.type === AST_NODE_TYPES.UnaryExpression) {
    return value.operator === '!';
  }
  if (value.type === AST_NODE_TYPES.BinaryExpression) {
    return COMPARISONS.has(value.operator);
  }
  return isBooleanLiteral(value);
}

function ownReturns(owner: FunctionNode): TSESTree.ReturnStatement[] {
  const returns: TSESTree.ReturnStatement[] = [];
  for (const current of depthFirst<object>(owner.body, objectChildren)) {
    if (
      isNode(current) &&
      current.type === AST_NODE_TYPES.ReturnStatement &&
      enclosingFunction(current) === owner
    ) {
      returns.push(current);
    }
  }
  return returns;
}

export function isBooleanFailureReturn(statement: TSESTree.ReturnStatement): boolean {
  const owner = enclosingFunction(statement);
  if (owner === undefined || !isBooleanLiteral(statement.argument)) {
    return false;
  }
  const others = ownReturns(owner).filter((other) => other !== statement);
  return others.length > 0 && others.every((other) => isBooleanValue(other.argument));
}

function setsFailureState(argument: TSESTree.Node | undefined): boolean {
  return (
    argument?.type === AST_NODE_TYPES.ObjectExpression &&
    argument.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        !property.computed &&
        property.key.type === AST_NODE_TYPES.Identifier &&
        FAILURE_STATE.test(property.key.name),
    )
  );
}

function namesFailure(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.Literal) {
    return typeof node.value === 'string' && FAILURE_STATE.test(node.value);
  }
  return node.type === AST_NODE_TYPES.Identifier && FAILURE_STATE.test(node.name);
}

function dispatchesFailure(call: TSESTree.CallExpression): boolean {
  return call.arguments.some((argument) =>
    [...depthFirst<object>(argument, objectChildren)].some(
      (node) => isNode(node) && namesFailure(node),
    ),
  );
}

export function recordsFailureState(call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  const calleeName =
    callee.type === AST_NODE_TYPES.MemberExpression ? propertyName(callee) : lastName(callee);
  if (calleeName === DISPATCH) {
    return dispatchesFailure(call);
  }
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return (
      (STATE_SETTER.test(callee.name) && FAILURE_STATE.test(callee.name.slice(3))) ||
      NOTIFIERS.has(callee.name)
    );
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = propertyName(callee) ?? '';
  if (name === 'setState') {
    return setsFailureState(call.arguments[0]);
  }
  return lastName(callee.object) === 'toast' || NOTIFIERS.has(name);
}

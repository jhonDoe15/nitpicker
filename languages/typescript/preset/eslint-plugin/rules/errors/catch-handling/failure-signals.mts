import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isNode } from '../../typed/node-views.mts';
import { depthFirst, objectChildren } from '../../../../../../../shared/traversal.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { lastName } from '../silent-catch/support/names.mts';
import { propertyName } from './catch-shapes.mts';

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
const SETTER_PREFIX = 'set';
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
  return ancestorsOf(node).find(isFunctionNode);
}

function isBooleanLiteral(statement: TSESTree.ReturnStatement): boolean {
  const { argument } = statement;
  return argument?.type === AST_NODE_TYPES.Literal && typeof argument.value === 'boolean';
}

function isBooleanValue(statement: TSESTree.ReturnStatement): boolean {
  const { argument } = statement;
  const value = argument === null ? undefined : unwrapOf(argument, TYPE_WRAPPERS);
  if (value === undefined) {
    return false;
  }
  if (value.type === AST_NODE_TYPES.UnaryExpression) {
    return value.operator === '!';
  }
  if (value.type === AST_NODE_TYPES.BinaryExpression) {
    return COMPARISONS.has(value.operator);
  }
  return value.type === AST_NODE_TYPES.Literal && typeof value.value === 'boolean';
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
  if (owner === undefined || !isBooleanLiteral(statement)) {
    return false;
  }
  const others = ownReturns(owner).filter((other) => other !== statement);
  return others.length > 0 && others.every((other) => isBooleanValue(other));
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

function settersFailure(name: string): boolean {
  return (
    (STATE_SETTER.test(name) && FAILURE_STATE.test(name.slice(SETTER_PREFIX.length))) ||
    NOTIFIERS.has(name)
  );
}

function membersFailure(call: TSESTree.CallExpression, callee: TSESTree.MemberExpression): boolean {
  const name = propertyName(callee) ?? '';
  if (name === 'setState') {
    return setsFailureState(call.arguments[0]);
  }
  return lastName(callee.object) === 'toast' || NOTIFIERS.has(name);
}

export function recordsFailureState(call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  const calleeName =
    callee.type === AST_NODE_TYPES.MemberExpression ? propertyName(callee) : lastName(callee);
  if (calleeName === DISPATCH) {
    return dispatchesFailure(call);
  }
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return settersFailure(callee.name);
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && membersFailure(call, callee);
}

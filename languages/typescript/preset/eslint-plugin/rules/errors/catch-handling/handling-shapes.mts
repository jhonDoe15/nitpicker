import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { isEmptyCollection, isEmptyObject } from '../silent-catch/recovery.mts';
import {
  isFailureName,
  lastName,
  memberName,
  saysFailure,
} from '../silent-catch/support/names.mts';
import { logLevel, propertyName } from './catch-shapes.mts';

const RESPONSE_METHODS = new Set([
  'status',
  'sendStatus',
  'setFailed',
  'setStatus',
  'setStatusCode',
  'serverError',
  'throw',
  'reject',
]);
const FAILURE_RESULT = /^(?:err|error|fail\w*|left|reject\w*)$/iu;
const ERROR_CLASS = /Error$/u;

export type Assignment = TSESTree.AssignmentExpression | TSESTree.UpdateExpression;

function endsProcess(
  callee: TSESTree.MemberExpression,
  name: string | undefined,
  call: TSESTree.CallExpression,
): boolean {
  const first = call.arguments[0];
  return (
    (lastName(callee.object) === 'process' && name === 'exit') ||
    (name === 'code' && first?.type === AST_NODE_TYPES.Literal && typeof first.value === 'number')
  );
}

export function isErrorResponse(call: TSESTree.CallExpression): boolean {
  const callee = call.callee;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === 'reject';
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = propertyName(callee);
  return (name !== undefined && RESPONSE_METHODS.has(name)) || endsProcess(callee, name, call);
}

export function passesNewError(call: TSESTree.CallExpression): boolean {
  return (
    logLevel(call) === undefined &&
    call.arguments.some((argument) => {
      const value = unwrapOf(argument, TYPE_WRAPPERS);
      return (
        value.type === AST_NODE_TYPES.NewExpression &&
        ERROR_CLASS.test(lastName(value.callee) ?? '')
      );
    })
  );
}

export function isFailureReturn(statement: TSESTree.ReturnStatement): boolean {
  const value =
    statement.argument === null ? undefined : unwrapOf(statement.argument, TYPE_WRAPPERS);
  if (value === undefined) {
    return false;
  }
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return FAILURE_RESULT.test(lastName(value.callee) ?? '');
  }
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return !isEmptyCollection(value);
  }
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? !isEmptyObject(value)
    : namesFailure(value);
}

function isConstant(name: string): boolean {
  return name === name.toUpperCase();
}

function isFailureMember(value: TSESTree.Node): boolean {
  const name = memberName(value);
  if (value.type !== AST_NODE_TYPES.MemberExpression || name === undefined) {
    return false;
  }
  const listed = /^[A-Z]/u.test(lastName(value.object) ?? '');
  return (listed || isConstant(name)) && isFailureName(name);
}

function namesFailure(value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.Literal) {
    return typeof value.value === 'string' && saysFailure(value.value);
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    return isConstant(value.name) && isFailureName(value.name);
  }
  return isFailureMember(value);
}

function memberRoot(node: TSESTree.Node): TSESTree.Node {
  return chainEnd(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression
      ? unwrapOf(current.object, TYPE_WRAPPERS)
      : undefined,
  );
}

function assignedRoot(assignment: Assignment): TSESTree.Node | undefined {
  const written =
    assignment.type === AST_NODE_TYPES.UpdateExpression ? assignment.argument : assignment.left;
  const target = unwrapOf(written, TYPE_WRAPPERS);
  if (
    target.type !== AST_NODE_TYPES.Identifier &&
    target.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  return memberRoot(target);
}

export function recordsOutside(assignment: Assignment, declared: ReadonlySet<string>): boolean {
  const root = assignedRoot(assignment);
  return (
    root !== undefined && !(root.type === AST_NODE_TYPES.Identifier && declared.has(root.name))
  );
}

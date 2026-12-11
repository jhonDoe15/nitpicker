import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
import { lastName, logLevel, propertyName } from './catch-shapes.mts';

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
  return (
    value.type === AST_NODE_TYPES.NewExpression ||
    (value.type === AST_NODE_TYPES.ObjectExpression && value.properties.length > 0)
  );
}

function patternParts(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ObjectPattern) {
    return node.properties.map((item) =>
      item.type === AST_NODE_TYPES.Property ? item.value : item,
    );
  }
  if (node.type === AST_NODE_TYPES.ArrayPattern) {
    return node.elements.flatMap((element) => (element ? [element] : []));
  }
  if (node.type === AST_NODE_TYPES.AssignmentPattern) {
    return [node.left];
  }
  return node.type === AST_NODE_TYPES.RestElement ? [node.argument] : [];
}

export function patternNames(pattern: TSESTree.Node | undefined): string[] {
  const names: string[] = [];
  const pending = pattern === undefined ? [] : [pattern];
  for (const node of pending) {
    if (node.type === AST_NODE_TYPES.Identifier) {
      names.push(node.name);
    }
    for (const part of patternParts(node)) {
      pending.push(part);
    }
  }
  return names;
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

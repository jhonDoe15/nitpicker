import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { lastName, logLevel, propertyName, unwrap } from './catch-shapes.mts';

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
const FAILURE_RESULT = /^(?:err|error|fail\w*|failure|left|reject\w*)$/iu;
const ERROR_CLASS = /Error$/u;

export type Assignment = TSESTree.AssignmentExpression | TSESTree.UpdateExpression;

export function isErrorResponse(call: TSESTree.CallExpression): boolean {
  const callee = call.callee;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === 'reject';
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = propertyName(callee);
  const first = call.arguments[0];
  return (
    (name !== undefined && RESPONSE_METHODS.has(name)) ||
    (lastName(callee.object) === 'process' && name === 'exit') ||
    (name === 'code' && first?.type === AST_NODE_TYPES.Literal && typeof first.value === 'number')
  );
}

export function passesNewError(call: TSESTree.CallExpression): boolean {
  return (
    logLevel(call) === undefined &&
    call.arguments.some((argument) => {
      const value = unwrap(argument);
      return (
        value.type === AST_NODE_TYPES.NewExpression &&
        ERROR_CLASS.test(lastName(value.callee) ?? '')
      );
    })
  );
}

export function isFailureReturn(statement: TSESTree.ReturnStatement): boolean {
  const value = statement.argument === null ? undefined : unwrap(statement.argument);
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

export function patternNames(pattern: TSESTree.Node | null): string[] {
  const names: string[] = [];
  const pending: (TSESTree.Node | null)[] = [pattern];
  for (const node of pending) {
    if (node?.type === AST_NODE_TYPES.Identifier) {
      names.push(node.name);
    } else if (node?.type === AST_NODE_TYPES.ObjectPattern) {
      pending.push(
        ...node.properties.map((item) =>
          item.type === AST_NODE_TYPES.Property ? item.value : item,
        ),
      );
    } else if (node?.type === AST_NODE_TYPES.ArrayPattern) {
      pending.push(...node.elements);
    } else if (node?.type === AST_NODE_TYPES.AssignmentPattern) {
      pending.push(node.left);
    } else if (node?.type === AST_NODE_TYPES.RestElement) {
      pending.push(node.argument);
    }
  }
  return names;
}

function assignedRoot(assignment: Assignment): TSESTree.Node | undefined {
  const target = unwrap(
    assignment.type === AST_NODE_TYPES.UpdateExpression ? assignment.argument : assignment.left,
  );
  if (
    target.type !== AST_NODE_TYPES.Identifier &&
    target.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  let root: TSESTree.Node = target;
  while (root.type === AST_NODE_TYPES.MemberExpression) {
    root = unwrap(root.object);
  }
  return root;
}

export function recordsOutside(assignment: Assignment, declared: ReadonlySet<string>): boolean {
  const root = assignedRoot(assignment);
  return (
    root !== undefined && !(root.type === AST_NODE_TYPES.Identifier && declared.has(root.name))
  );
}

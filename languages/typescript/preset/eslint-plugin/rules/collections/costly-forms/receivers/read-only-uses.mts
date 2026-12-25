import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { memberName, methodCallOn, outerOf, unwrapped } from '../repeated-runs.mts';

const READ_METHODS = new Set([
  'at',
  'concat',
  'entries',
  'every',
  'filter',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'flatMap',
  'forEach',
  'includes',
  'indexOf',
  'join',
  'keys',
  'lastIndexOf',
  'map',
  'reduce',
  'reduceRight',
  'slice',
  'some',
  'values',
]);
const COMPARISONS = new Set(['===', '!==', '==', '!=']);

export function isAssignmentTarget(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  const { parent } = outer;
  return isOperatorTarget(parent, outer) || isPatternTarget(parent, outer);
}

function isOperatorTarget(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  return (
    (parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === outer) ||
    parent?.type === AST_NODE_TYPES.UpdateExpression ||
    (parent?.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'delete')
  );
}

type LeftHolder = TSESTree.AssignmentPattern | TSESTree.ForOfStatement | TSESTree.ForInStatement;

function isLeftHolder(node: TSESTree.Node | undefined): node is LeftHolder {
  return (
    node?.type === AST_NODE_TYPES.AssignmentPattern ||
    node?.type === AST_NODE_TYPES.ForOfStatement ||
    node?.type === AST_NODE_TYPES.ForInStatement
  );
}

function isPatternTarget(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  if (parent?.type === AST_NODE_TYPES.ArrayPattern || parent?.type === AST_NODE_TYPES.RestElement) {
    return true;
  }
  return isLeftHolder(parent) ? parent.left === outer : isDestructuredValue(parent, outer);
}

function isDestructuredValue(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  return (
    parent?.type === AST_NODE_TYPES.Property &&
    parent.value === outer &&
    parent.parent.type === AST_NODE_TYPES.ObjectPattern
  );
}

function isCopyingUse(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  if (parent?.type === AST_NODE_TYPES.ForOfStatement) {
    return parent.right === outer;
  }
  if (parent?.type === AST_NODE_TYPES.SpreadElement) {
    return parent.parent.type === AST_NODE_TYPES.ArrayExpression;
  }
  return (
    parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === outer &&
    parent.id.type === AST_NODE_TYPES.ArrayPattern
  );
}

export function isHookDependency(parent: TSESTree.Node | undefined): boolean {
  if (parent?.type !== AST_NODE_TYPES.ArrayExpression) {
    return false;
  }
  const call = parent.parent;
  return (
    call.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[1] === parent &&
    call.callee.type === AST_NODE_TYPES.Identifier &&
    /^use[A-Z]/u.test(call.callee.name)
  );
}

export function isReadOnlyUse(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  if (isCopyingUse(outer.parent, outer) || isHookDependency(outer.parent)) {
    return true;
  }
  const method = methodCallOn(node);
  if (method === undefined) {
    return false;
  }
  if (method.call !== undefined) {
    return method.name !== undefined && READ_METHODS.has(method.name);
  }
  return (
    (method.name === 'length' || method.name === undefined) && !isAssignmentTarget(method.member)
  );
}

export function isPrivateField(classBody: TSESTree.ClassBody, field: string): boolean {
  return classBody.body.some((element) => {
    if (element.type === AST_NODE_TYPES.PropertyDefinition) {
      const { key } = element;
      return (
        !element.computed &&
        ((key.type === AST_NODE_TYPES.PrivateIdentifier && `#${key.name}` === field) ||
          (key.type === AST_NODE_TYPES.Identifier &&
            key.name === field &&
            element.accessibility === 'private'))
      );
    }
    return (
      element.type === AST_NODE_TYPES.MethodDefinition &&
      element.kind === 'constructor' &&
      element.value.params.some(
        (parameter) =>
          parameter.type === AST_NODE_TYPES.TSParameterProperty &&
          parameter.accessibility === 'private' &&
          parameter.parameter.type === AST_NODE_TYPES.Identifier &&
          parameter.parameter.name === field,
      )
    );
  });
}

export function isDedupeComparison(
  call: TSESTree.Node,
  isIndexParameter: (identifier: TSESTree.Identifier) => boolean,
): boolean {
  const outer = outerOf(call);
  const comparison = outer.parent;
  if (
    comparison?.type !== AST_NODE_TYPES.BinaryExpression ||
    !COMPARISONS.has(comparison.operator)
  ) {
    return false;
  }
  const other = unwrapped(comparison.left === outer ? comparison.right : comparison.left);
  return other.type === AST_NODE_TYPES.Identifier && isIndexParameter(other);
}

export function fieldNameOf(member: TSESTree.MemberExpression): string | undefined {
  if (member.property.type === AST_NODE_TYPES.PrivateIdentifier) {
    return `#${member.property.name}`;
  }
  return memberName(member);
}

export function indexParameterOf(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): TSESTree.Node | undefined {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  return definition?.type === TSESLint.Scope.DefinitionType.Parameter &&
    'params' in definition.node &&
    definition.node.params[1] === definition.name
    ? definition.node
    : undefined;
}

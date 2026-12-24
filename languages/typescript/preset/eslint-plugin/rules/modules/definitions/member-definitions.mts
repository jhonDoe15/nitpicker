import { containedValues } from '../../analysis/static-shapes.mts';
import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { chainOf, depthFirst } from '../../typed/node-views.mts';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
import { calleeNameOf } from '../../typed/syntax-views.mts';

const { DefinitionType } = TSESLint.Scope;
const GLOBAL_OBJECT = 'Object';
const DESCRIPTOR_CALLS = new Set(['assign', 'defineProperty', 'defineProperties']);
const FRESH_VALUES = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassExpression,
]);
const DEFINITION_LEAVES = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassExpression,
  AST_NODE_TYPES.Literal,
]);

const ARITHMETIC = new Set(['+', '-', '*', '/', '%', '**', '<<', '>>', '>>>', '|', '&', '^']);
const SIGNS = new Set(['+', '-']);
const BELOW_ROOT = -2;

type ValueWrapper =
  | TSESTree.TSAsExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSTypeAssertion;

function isValueWrapper(node: TSESTree.Node): node is ValueWrapper {
  return (
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSTypeAssertion
  );
}

function isStaticChain(node: TSESTree.Node): boolean {
  const end = chainEnd(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression && !current.computed
      ? current.object
      : undefined,
  );
  return end.type === AST_NODE_TYPES.Identifier;
}

function isPlainKey(property: TSESTree.Property | TSESTree.MemberExpression): boolean {
  const key = property.type === AST_NODE_TYPES.Property ? property.key : property.property;
  return (
    !property.computed ||
    key.type === AST_NODE_TYPES.Literal ||
    key.type === AST_NODE_TYPES.Identifier ||
    isStaticChain(key)
  );
}

function memberRoot(node: TSESTree.Node): TSESTree.Identifier | undefined {
  const end = chainEnd(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression && isPlainKey(current)
      ? current.object
      : undefined,
  );
  return end.type === AST_NODE_TYPES.Identifier ? end : undefined;
}

function assignedRight(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.AssignmentExpression ? node.right : undefined;
}

function assignmentChain(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf(node, assignedRight);
}

function isFreshObject(init: TSESTree.Node): boolean {
  const value = chainEnd(init, assignedRight);
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return FRESH_VALUES.has(value.type);
  }
  const { callee } = value;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberRoot(callee)?.name === GLOBAL_OBJECT &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'create'
  );
}

function isTopLevel(variable: TSESLint.Scope.Variable): boolean {
  return variable.scope.block.type === AST_NODE_TYPES.Program;
}

function isLocalDefinition(context: SourceContext, identifier: TSESTree.Identifier): boolean {
  const variable = findVariable(context, identifier, identifier.name);
  const definition = variable && isTopLevel(variable) ? variable.defs.at(0) : undefined;
  return definition !== undefined && isDefinedHere(definition);
}

function isDefinedHere(definition: TSESLint.Scope.Definition): boolean {
  if (
    definition.type === DefinitionType.FunctionName ||
    definition.type === DefinitionType.ClassName
  ) {
    return true;
  }
  return (
    definition.type === DefinitionType.Variable &&
    definition.node.init !== null &&
    isFreshObject(definition.node.init)
  );
}

function isLocalMember(context: SourceContext, node: TSESTree.Node): boolean {
  const root = memberRoot(node);
  return root !== undefined && isLocalDefinition(context, root);
}

function isStaticTemplate(value: TSESTree.Node): boolean {
  return value.type === AST_NODE_TYPES.TemplateLiteral && value.expressions.length === 0;
}

function isDefinitionLeaf(value: TSESTree.Node): boolean {
  const inner = chainEnd(value, (current) =>
    isValueWrapper(current) ? current.expression : undefined,
  );
  if (inner.type === AST_NODE_TYPES.Identifier || inner.type === AST_NODE_TYPES.MemberExpression) {
    return isStaticChain(inner);
  }
  return DEFINITION_LEAVES.has(inner.type) || isStaticTemplate(inner);
}

function isArithmetic(node: TSESTree.Node): node is TSESTree.BinaryExpression {
  return node.type === AST_NODE_TYPES.BinaryExpression && ARITHMETIC.has(node.operator);
}

function isSigned(node: TSESTree.Node): node is TSESTree.UnaryExpression {
  return node.type === AST_NODE_TYPES.UnaryExpression && SIGNS.has(node.operator);
}

function nestedValues(node: TSESTree.Node): TSESTree.Node[] {
  if (isArithmetic(node)) {
    return [node.left, node.right];
  }
  return isSigned(node) ? [node.argument] : containedValues(node);
}

function isDefinitionPart(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return node.properties.every(
      (property) => property.type === AST_NODE_TYPES.Property && isPlainKey(property),
    );
  }
  return (
    node.type === AST_NODE_TYPES.ArrayExpression ||
    isArithmetic(node) ||
    isSigned(node) ||
    isDefinitionLeaf(node)
  );
}

function definitionNodes(value: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst(value, nestedValues)];
}

function isDefinitionValue(value: TSESTree.Node): boolean {
  return definitionNodes(value).every((node) => isDefinitionPart(node));
}

function isExportedValue(value: TSESTree.Node): boolean {
  return (
    isDefinitionValue(value) &&
    definitionNodes(value).every((node) => node.type !== AST_NODE_TYPES.ClassExpression)
  );
}

function isGlobalDescriptor(context: SourceContext, callee: TSESTree.Node): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === GLOBAL_OBJECT &&
    (findVariable(context, callee.object, GLOBAL_OBJECT)?.defs.length ?? 0) === 0 &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    DESCRIPTOR_CALLS.has(callee.property.name)
  );
}

function isDescriptorCall(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const [target, ...rest] = call.arguments;
  return (
    isGlobalDescriptor(context, call.callee) &&
    target !== undefined &&
    isLocalMember(context, target) &&
    rest.every((argument) => isDefinitionValue(argument))
  );
}

function isMemberAssignment(context: SourceContext, node: TSESTree.AssignmentExpression): boolean {
  return (
    node.operator === '=' &&
    node.left.type === AST_NODE_TYPES.MemberExpression &&
    isLocalMember(context, node.left)
  );
}

function isMemberAssignmentLink(context: SourceContext, node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.AssignmentExpression && isMemberAssignment(context, node);
}

function isGlobalName(context: SourceContext, identifier: TSESTree.Identifier): boolean {
  return (findVariable(context, identifier, identifier.name)?.defs.length ?? 0) === 0;
}

function isExportTarget(context: SourceContext, node: TSESTree.Node): boolean {
  const root = memberRoot(node);
  if (root === undefined || !isGlobalName(context, root)) {
    return false;
  }
  if (root.name === 'exports') {
    return true;
  }
  const member = chainOf(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression ? current.object : undefined,
  ).at(BELOW_ROOT);
  return (
    root.name === 'module' &&
    member?.type === AST_NODE_TYPES.MemberExpression &&
    !member.computed &&
    calleeNameOf(member) === 'exports'
  );
}

function isExportLink(context: SourceContext, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.operator === '=' &&
    isExportTarget(context, node.left)
  );
}

function assignedValue(
  expression: TSESTree.Node,
  isLink: (link: TSESTree.Node) => boolean,
): TSESTree.Node | undefined {
  const chain = assignmentChain(expression);
  const links = chain.slice(0, -1);
  return links.length > 0 && links.every((link) => isLink(link)) ? chain.at(-1) : undefined;
}

function writesMember(expression: TSESTree.Node): boolean {
  return assignmentChain(expression).some(
    (link) =>
      link.type === AST_NODE_TYPES.AssignmentExpression &&
      link.left.type === AST_NODE_TYPES.MemberExpression,
  );
}

export function isConstantExport(context: SourceContext, expression: TSESTree.Node): boolean {
  const value = assignedValue(expression, (link) => isExportLink(context, link));
  return value !== undefined && writesMember(expression) && isExportedValue(value);
}

export function isMemberDefinition(context: SourceContext, expression: TSESTree.Node): boolean {
  if (expression.type === AST_NODE_TYPES.CallExpression) {
    return isDescriptorCall(context, expression);
  }
  const value = assignedValue(expression, (link) => isMemberAssignmentLink(context, link));
  return value !== undefined && isDefinitionValue(value);
}

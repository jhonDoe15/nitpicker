import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { chainOf, depthFirst } from '../../typed/node-views.mts';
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

const ARITHMETIC = new Set(['+', '-', '*', '/', '%', '**', '<<', '>>', '|']);
const SIGNS = new Set(['+', '-']);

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

function lastOf(start: TSESTree.Node, next: (node: TSESTree.Node) => TSESTree.Node | undefined) {
  return chainOf(start, next).at(-1) ?? start;
}

function isStaticChain(node: TSESTree.Node): boolean {
  const end = lastOf(node, (current) =>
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
  const end = lastOf(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression && isPlainKey(current)
      ? current.object
      : undefined,
  );
  return end.type === AST_NODE_TYPES.Identifier ? end : undefined;
}

function assignmentChain(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf(node, (current) =>
    current.type === AST_NODE_TYPES.AssignmentExpression ? current.right : undefined,
  );
}

function isFreshObject(init: TSESTree.Node): boolean {
  const value = assignmentChain(init).at(-1) ?? init;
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
  const definition = variable?.defs.at(0);
  if (variable === undefined || definition === undefined || !isTopLevel(variable)) {
    return false;
  }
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
  const inner = lastOf(value, (current) =>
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
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return node.properties.map((property) =>
      property.type === AST_NODE_TYPES.Property ? property.value : property,
    );
  }
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return node.elements.filter((element) => element !== null);
  }
  if (isArithmetic(node)) {
    return [node.left, node.right];
  }
  return isSigned(node) ? [node.argument] : [];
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

function isDefinitionValue(value: TSESTree.Node): boolean {
  return [...depthFirst(value, nestedValues)].every((node) => isDefinitionPart(node));
}

function isDescriptorCall(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  const [target, ...rest] = call.arguments;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === GLOBAL_OBJECT &&
    (findVariable(context, callee.object, GLOBAL_OBJECT)?.defs.length ?? 0) === 0 &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    DESCRIPTOR_CALLS.has(callee.property.name) &&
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

function exportPath(node: TSESTree.Node): (string | undefined)[] {
  const chain = chainOf(node, (current) =>
    current.type === AST_NODE_TYPES.MemberExpression && !current.computed
      ? current.object
      : undefined,
  );
  return chain.map(calleeNameOf).reverse();
}

function isExportTarget(context: SourceContext, node: TSESTree.Node): boolean {
  const root = memberRoot(node);
  if (root === undefined || !isGlobalName(context, root)) {
    return false;
  }
  const [first, second] = exportPath(node);
  return first === 'exports' || (first === 'module' && second === 'exports');
}

function isExportLink(context: SourceContext, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.operator === '=' &&
    isExportTarget(context, node.left)
  );
}

export function isConstantExport(context: SourceContext, expression: TSESTree.Node): boolean {
  const chain = assignmentChain(expression);
  const value = chain.at(-1);
  const links = chain.slice(0, -1);
  return (
    value !== undefined &&
    links.length > 0 &&
    links.every((link) => isExportLink(context, link)) &&
    isDefinitionValue(value)
  );
}

export function isMemberDefinition(context: SourceContext, expression: TSESTree.Node): boolean {
  if (expression.type === AST_NODE_TYPES.CallExpression) {
    return isDescriptorCall(context, expression);
  }
  const chain = assignmentChain(expression);
  const value = chain.at(-1);
  const links = chain.slice(0, -1);
  return (
    value !== undefined &&
    links.length > 0 &&
    links.every((link) => isMemberAssignmentLink(context, link)) &&
    isDefinitionValue(value)
  );
}

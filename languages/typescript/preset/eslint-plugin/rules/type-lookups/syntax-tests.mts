import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { contains } from '../analysis/ancestry.mts';
import { findVariable, type SourceContext } from '../analysis/constant-resolution.mts';
import type { Walk } from './walk-contexts.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

export type TestScope = {
  readonly context: SourceContext;
  readonly walk: Walk;
  readonly lookupName: string | undefined;
};

const { DefinitionType } = TSESLint.Scope;
const CHEAP_METHODS = new Set(['has', 'includes', 'startsWith', 'endsWith', 'test', 'getText']);
const KIND_PROPERTIES = new Set(['kind', 'type']);
const EQUALITY = new Set(['===', '!==', '==', '!=']);
const MAX_DEPTH = 3;
const KIND_TEST = /^is[A-Z]\w*$/u;

function isTypeScriptImport(context: SourceContext, identifier: TSESTree.Identifier): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  return (
    definition?.type === DefinitionType.ImportBinding &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    definition.parent.source.value === 'typescript'
  );
}

function isTypeScriptKindCall(context: SourceContext, callee: TSESTree.Expression): boolean {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return KIND_TEST.test(callee.name) && isTypeScriptImport(context, callee);
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    KIND_TEST.test(callee.property.name) &&
    isTypeScriptImport(context, callee.object)
  );
}

type Pending = { readonly node: TSESTree.Node; readonly depth: number };
type Expansion = readonly Pending[] | undefined;

function at(depth: number, nodes: readonly TSESTree.Node[]): Pending[] {
  return nodes.map((node) => ({ node, depth }));
}

function constantInit(
  variable: TSESLint.Scope.Variable | undefined,
  definition: TSESLint.Scope.Definition,
): TSESTree.Node | undefined {
  return variable?.defs.length === 1 &&
    definition.type === DefinitionType.Variable &&
    definition.parent.kind === 'const'
    ? (definition.node.init ?? undefined)
    : undefined;
}

function cheapLocal(scope: TestScope, identifier: TSESTree.Identifier, depth: number): Expansion {
  const variable = findVariable(scope.context, identifier, identifier.name);
  const definition = variable?.defs[0];
  if (definition === undefined) {
    return variable === undefined ? [] : undefined;
  }
  if (!contains(scope.walk.body, definition.name)) {
    return [];
  }
  const init = constantInit(variable, definition);
  return init === undefined ? undefined : at(depth + 1, [init]);
}

function identifierChildren(scope: TestScope, node: TSESTree.Identifier, depth: number): Expansion {
  if (node.name === scope.lookupName) {
    return undefined;
  }
  return node.name === scope.walk.nodeName || node.name === 'undefined'
    ? []
    : cheapLocal(scope, node, depth);
}

function isCheapMethod(callee: TSESTree.Node): callee is TSESTree.MemberExpression {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    CHEAP_METHODS.has(callee.property.name)
  );
}

function callChildren(scope: TestScope, node: TSESTree.CallExpression, depth: number): Expansion {
  if (node.arguments.some((argument) => argument.type === AST_NODE_TYPES.SpreadElement)) {
    return undefined;
  }
  const { callee } = node;
  if (isTypeScriptKindCall(scope.context, callee)) {
    return at(depth, node.arguments);
  }
  return isCheapMethod(callee) ? at(depth, [...node.arguments, callee.object]) : undefined;
}

function shapeChildren(node: TSESTree.Node, depth: number): Expansion {
  switch (node.type) {
    case AST_NODE_TYPES.Literal:
      return [];
    case AST_NODE_TYPES.TemplateLiteral:
      return at(depth, node.expressions);
    case AST_NODE_TYPES.MemberExpression:
      return at(depth, node.computed ? [node.object, node.property] : [node.object]);
    case AST_NODE_TYPES.ChainExpression:
    case AST_NODE_TYPES.TSNonNullExpression:
    case AST_NODE_TYPES.TSAsExpression:
      return at(depth, [node.expression]);
    default:
      return undefined;
  }
}

function expand(scope: TestScope, node: TSESTree.Node, depth: number): Expansion {
  switch (node.type) {
    case AST_NODE_TYPES.Identifier:
      return identifierChildren(scope, node, depth);
    case AST_NODE_TYPES.CallExpression:
      return callChildren(scope, node, depth);
    case AST_NODE_TYPES.UnaryExpression:
      return node.operator === 'delete' ? undefined : at(depth, [node.argument]);
    case AST_NODE_TYPES.BinaryExpression:
    case AST_NODE_TYPES.LogicalExpression:
      return at(depth, [node.left, node.right]);
    default:
      return shapeChildren(node, depth);
  }
}

export function isSyntaxOnly(scope: TestScope, node: TSESTree.Node): boolean {
  const pending: Pending[] = [{ node, depth: 0 }];
  for (const item of pending) {
    const children = item.depth > MAX_DEPTH ? undefined : expand(scope, item.node, item.depth);
    if (children === undefined) {
      return false;
    }
    appendAll(pending, children);
  }
  return true;
}

function isKindOperand(scope: TestScope, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier &&
    KIND_PROPERTIES.has(node.property.name) &&
    isSyntaxOnly(scope, node.object)
  );
}

function isKindValue(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string') ||
    (node.type === AST_NODE_TYPES.MemberExpression && !node.computed)
  );
}

function isKindCallLeaf(scope: TestScope, node: TSESTree.CallExpression): boolean {
  return (
    isTypeScriptKindCall(scope.context, node.callee) &&
    node.arguments.length === 1 &&
    node.arguments.every((argument) => isSyntaxOnly(scope, argument))
  );
}

function isKindLeaf(scope: TestScope, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return isKindCallLeaf(scope, node);
  }
  return (
    node.type === AST_NODE_TYPES.BinaryExpression &&
    EQUALITY.has(node.operator) &&
    ((isKindOperand(scope, node.left) && isKindValue(node.right)) ||
      (isKindOperand(scope, node.right) && isKindValue(node.left)))
  );
}

function kindParts(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return [node.left, node.right];
  }
  return node.type === AST_NODE_TYPES.UnaryExpression && node.operator === '!'
    ? [node.argument]
    : [];
}

export function isKindTest(scope: TestScope, node: TSESTree.Node): boolean {
  const pending: TSESTree.Node[] = [node];
  for (const item of pending) {
    const parts = kindParts(item);
    if (parts.length === 0 && !isKindLeaf(scope, item)) {
      return false;
    }
    appendAll(pending, parts);
  }
  return true;
}

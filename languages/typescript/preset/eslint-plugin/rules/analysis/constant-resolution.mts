import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isNode, type SourceCode } from '../typed/node-views.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
import { scopeChain } from './ancestry/ancestry.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

export type SourceContext = { readonly sourceCode: SourceCode };
type MaybeNode = TSESTree.Node | undefined;
type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;
type NumericEntry = {
  readonly node: MaybeNode;
  readonly depth: number;
  readonly parent?: NumericEntry | undefined;
};

type FunctionNameNode = TSESLint.Scope.Definitions.FunctionNameDefinition['node'];

const { DefinitionType } = TSESLint.Scope;

function typeWrapped(node: TSESTree.Node): TSESTree.Expression | undefined {
  return node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSTypeAssertion
    ? node.expression
    : undefined;
}

const MAX_RESOLVE_DEPTH = 8;

export function isFunctionNode(node: unknown): node is FunctionNode {
  return (
    isNode(node) &&
    (node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
      node.type === AST_NODE_TYPES.FunctionExpression ||
      node.type === AST_NODE_TYPES.FunctionDeclaration)
  );
}

export function stringValue(node: unknown): string | undefined {
  if (!isNode(node)) {
    return undefined;
  }
  if (node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string') {
    return node.value;
  }
  if (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0) {
    return node.quasis[0]?.value.cooked ?? undefined;
  }
  return undefined;
}

export function findVariable(
  context: SourceContext,
  node: TSESTree.Node,
  name: string,
): TSESLint.Scope.Variable | undefined {
  for (const scope of scopeChain(context.sourceCode.getScope(node))) {
    const variable = scope.set.get(name);
    if (variable) {
      return variable;
    }
  }
  return undefined;
}

export function referencesOf(
  context: SourceContext,
  node: TSESTree.Node,
  name: string,
): readonly TSESLint.Scope.Reference[] {
  return findVariable(context, node, name)?.references ?? [];
}

export function soleDefinition(
  context: SourceContext,
  node: TSESTree.Identifier,
): TSESLint.Scope.Definition | undefined {
  const variable = findVariable(context, node, node.name);
  return variable?.defs.length === 1 ? variable.defs[0] : undefined;
}

function constantValue(definition: TSESLint.Scope.Definition | undefined) {
  return definition?.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier
    ? (definition.node.init ?? undefined)
    : undefined;
}

function constantInitializer(
  context: SourceContext,
  node: MaybeNode,
  depth: number,
): TSESTree.Expression | undefined {
  if (node?.type !== AST_NODE_TYPES.Identifier || depth > MAX_RESOLVE_DEPTH) {
    return undefined;
  }
  return constantValue(soleDefinition(context, node));
}

function unwrapTypes(node: TSESTree.Node): TSESTree.Node | undefined {
  return chainOf<TSESTree.Node>(node, typeWrapped).at(-1);
}

export function resolveConstant(
  context: SourceContext,
  node: TSESTree.Node,
  depth?: number,
): TSESTree.Node;
export function resolveConstant(context: SourceContext, node: MaybeNode, depth?: number): MaybeNode;
export function resolveConstant(context: SourceContext, node: MaybeNode, depth = 0): MaybeNode {
  const chain: MaybeNode[] = node ? [unwrapTypes(node)] : [node];
  for (const current of chain) {
    const next = constantInitializer(context, current, depth + chain.length - 1);
    if (next) {
      chain.push(unwrapTypes(next));
    }
  }
  return chain.at(-1);
}

function constantFunction(
  definition: TSESLint.Scope.Definition | undefined,
): FunctionNode | undefined {
  if (definition?.type !== DefinitionType.Variable || definition.parent.kind !== 'const') {
    return undefined;
  }
  const { init } = definition.node;
  return isFunctionNode(init) ? init : undefined;
}

export function resolveFunction(
  context: SourceContext,
  node: MaybeNode,
): FunctionNode | FunctionNameNode | undefined {
  if (node?.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const definition = soleDefinition(context, node);
  return definition?.type === DefinitionType.FunctionName
    ? definition.node
    : constantFunction(definition);
}

const NUMBER_OPERATORS: Readonly<Record<string, (left: number, right: number) => number>> = {
  '*': (left, right) => left * right,
  '+': (left, right) => left + right,
  '-': (left, right) => left - right,
  '/': (left, right) => left / right,
};

function operandNodes(node: MaybeNode): TSESTree.Node[] {
  if (node?.type === AST_NODE_TYPES.UnaryExpression && ['-', '+'].includes(node.operator)) {
    return [node.argument];
  }
  if (
    node?.type === AST_NODE_TYPES.BinaryExpression &&
    Object.hasOwn(NUMBER_OPERATORS, node.operator)
  ) {
    return [node.left, node.right];
  }
  return [];
}

function numericEntry(context: SourceContext, { node, depth, parent }: NumericEntry): NumericEntry {
  return {
    node: depth > MAX_RESOLVE_DEPTH ? undefined : resolveConstant(context, node),
    depth,
    parent,
  };
}

function numericEntries(context: SourceContext, root: NumericEntry): readonly NumericEntry[] {
  const entries = [root];
  for (const entry of entries) {
    const operands = operandNodes(entry.node).map((node) => ({
      node,
      depth: entry.depth + 1,
      parent: entry,
    }));
    appendAll(
      entries,
      operands.map((operand) => numericEntry(context, operand)),
    );
  }
  return entries;
}

function signed(node: MaybeNode, value: number): number {
  return node?.type === AST_NODE_TYPES.UnaryExpression && node.operator === '-' ? -value : value;
}

function applied(node: MaybeNode, [left, right]: readonly number[]): number | undefined {
  if (left === undefined) {
    return undefined;
  }
  if (node?.type === AST_NODE_TYPES.BinaryExpression && right !== undefined) {
    return NUMBER_OPERATORS[node.operator]?.(left, right);
  }
  return signed(node, left);
}

function numericValue(
  node: MaybeNode,
  operands: readonly (number | undefined)[],
): number | undefined {
  if (node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'number') {
    return node.value;
  }
  const numbers = operands.filter((value) => value !== undefined);
  return numbers.length < operands.length ? undefined : applied(node, numbers);
}

export function constantNumber(
  context: SourceContext,
  node: MaybeNode,
  depth = 0,
): number | undefined {
  const root = numericEntry(context, { node, depth });
  const values = new Map<NumericEntry, number | undefined>();
  const entries = numericEntries(context, root);
  for (const entry of entries.toReversed()) {
    const operands = entries
      .filter(({ parent }) => parent === entry)
      .map((operand) => values.get(operand));
    values.set(entry, numericValue(entry.node, operands));
  }
  return values.get(root);
}

export function isImportedFrom(
  context: SourceContext,
  identifier: TSESTree.Identifier,
  source: string,
): boolean {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  return (
    definition?.type === TSESLint.Scope.DefinitionType.ImportBinding &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    definition.parent.source.value === source
  );
}

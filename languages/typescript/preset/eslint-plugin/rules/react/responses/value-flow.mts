import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Variable } from '../../caches/scope-names.mts';
import { nodeChildren, type SourceCode } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import {
  isFunctionNode,
  isPropertyName,
  nodesOutsideNestedFunctions,
  type FunctionNode,
} from '../react-effects.mts';

export type Values = ReadonlySet<Variable>;
export type Run = {
  readonly fn: FunctionNode;
  readonly text: Values;
  readonly call?: TSESTree.CallExpression;
};

const OUTER_SCOPES = new Set<string>(['module', 'global']);

type Binding = { readonly names: readonly Variable[]; readonly value: TSESTree.Node };

type Children = (node: TSESTree.Node) => readonly TSESTree.Node[];

function childrenOutsideAwaits(node: TSESTree.Node): readonly TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.AwaitExpression ? [] : nodeChildren(node);
}

function valueNames(root: TSESTree.Node, children: Children): TSESTree.Identifier[] {
  return [...depthFirst(root, children)].filter(
    (node): node is TSESTree.Identifier =>
      node.type === AST_NODE_TYPES.Identifier && !isPropertyName(node),
  );
}

export function variablesIn(sourceCode: SourceCode, root: TSESTree.Node): Variable[] {
  return valueNames(root, nodeChildren).flatMap((name) => variableNamed(sourceCode, name) ?? []);
}

export function mentionsOutsideAwaits(
  sourceCode: SourceCode,
  root: TSESTree.Node,
  values: Values,
): boolean {
  return valueNames(root, childrenOutsideAwaits).some((name) => {
    const variable = variableNamed(sourceCode, name);
    return variable !== undefined && values.has(variable);
  });
}

export function mentions(sourceCode: SourceCode, root: TSESTree.Node, values: Values): boolean {
  return variablesIn(sourceCode, root).some((variable) => values.has(variable));
}

export function declaredBy(sourceCode: SourceCode, node: TSESTree.Node): readonly Variable[] {
  return sourceCode.getDeclaredVariables(node);
}

function bindingOf(sourceCode: SourceCode, node: TSESTree.Node): Binding | undefined {
  if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
    return { names: declaredBy(sourceCode, node), value: node.init };
  }
  if (node.type !== AST_NODE_TYPES.AssignmentExpression) {
    return undefined;
  }
  const { left, right } = node;
  const isKept = left.type !== AST_NODE_TYPES.MemberExpression;
  return { names: isKept ? variablesIn(sourceCode, left) : [], value: right };
}

export function bindingsIn(sourceCode: SourceCode, fn: FunctionNode): Binding[] {
  return nodesOutsideNestedFunctions(fn)
    .flatMap((node) => bindingOf(sourceCode, node) ?? [])
    .toSorted((one, other) => one.value.range[0] - other.value.range[0]);
}

export function grown(
  start: Iterable<Variable>,
  bindings: readonly Binding[],
  carries: (value: TSESTree.Node, values: Values) => boolean,
): Values {
  const values = new Set(start);
  for (const { names, value } of bindings) {
    const isCarried = !isFunctionNode(value) && carries(value, values);
    for (const name of isCarried ? names : []) {
      values.add(name);
    }
  }
  return values;
}

export function isInside(variable: Variable): boolean {
  return !OUTER_SCOPES.has(variable.scope.type) && variable.defs.length > 0;
}

export function isReassigned(variable: Variable): boolean {
  return variable.references.some((reference) => reference.isWrite() && reference.init !== true);
}

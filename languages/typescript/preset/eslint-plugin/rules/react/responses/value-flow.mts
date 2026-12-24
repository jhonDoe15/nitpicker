import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nodeChildren, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import {
  isFunctionNode,
  isPropertyName,
  nodesOutsideNestedFunctions,
  type FunctionNode,
} from '../react-effects.mts';

export type Variable = TSESLint.Scope.Variable;
export type Values = ReadonlySet<Variable>;
export type Run = {
  readonly fn: FunctionNode;
  readonly text: Values;
  readonly call?: TSESTree.CallExpression;
};

const OUTER_SCOPES = new Set<string>(['module', 'global']);

type Binding = { readonly names: readonly Variable[]; readonly value: TSESTree.Node };

function valueNames(root: TSESTree.Node, outsideAwaits?: boolean): TSESTree.Identifier[] {
  const found: TSESTree.Identifier[] = [];
  const pending = [root];
  for (let node = pending.pop(); node !== undefined; node = pending.pop()) {
    if (node.type === AST_NODE_TYPES.Identifier && !isPropertyName(node)) {
      found.push(node);
    }
    if (outsideAwaits !== true || node.type !== AST_NODE_TYPES.AwaitExpression) {
      appendAll(pending, nodeChildren(node));
    }
  }
  return found;
}

export function variablesIn(sourceCode: SourceCode, root: TSESTree.Node): Variable[] {
  return valueNames(root).flatMap((name) => variableNamed(sourceCode, name) ?? []);
}

export function mentionsOutsideAwaits(
  sourceCode: SourceCode,
  root: TSESTree.Node,
  values: Values,
): boolean {
  return valueNames(root, true).some((name) => {
    const variable = variableNamed(sourceCode, name);
    return variable !== undefined && values.has(variable);
  });
}

export function mentions(sourceCode: SourceCode, root: TSESTree.Node, values: Values): boolean {
  return variablesIn(sourceCode, root).some((variable) => values.has(variable));
}

function bindingOf(sourceCode: SourceCode, node: TSESTree.Node): Binding | undefined {
  if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
    return { names: sourceCode.getDeclaredVariables?.(node) ?? [], value: node.init };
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
    if (!isFunctionNode(value) && carries(value, values)) {
      for (const name of names) {
        values.add(name);
      }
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

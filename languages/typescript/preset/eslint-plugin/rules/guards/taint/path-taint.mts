import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceContext } from '../../analysis/constant-resolution.mts';
import { importedCalleeName, type ModuleBindings } from '../../analysis/subprocess-calls.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapOf } from '../../typed/syntax-views.mts';
import { CONTAINMENT_WRAPPERS } from '../path-containment.mts';
import { dotsSurround, removesEveryDot } from '../containment/dot-segments.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

type Node = TSESTree.Node;
export type Scope = {
  readonly context: SourceContext;
  readonly sourceCode: SourceCode;
  fs: ModuleBindings;
  pathModule: ModuleBindings;
};

const { DefinitionType } = TSESLint.Scope;

export const MAX_TAINT_STEPS = 50;

export function boundValues(sourceCode: SourceCode, identifier: TSESTree.Identifier): Node[] {
  const variable = variableNamed(sourceCode, identifier);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : undefined;
  if (variable === undefined || definition?.type !== DefinitionType.Variable) {
    return [];
  }
  const writes = variable.references.flatMap((reference) => {
    const { writeExpr } = reference;
    return reference.isWrite() && writeExpr !== null && writeExpr !== undefined ? [writeExpr] : [];
  });
  const loop = definition.parent.parent;
  const iteration =
    loop.type === AST_NODE_TYPES.ForOfStatement && loop.left === definition.parent
      ? loop.right
      : undefined;
  const values = [definition.node.init, iteration, ...writes].flatMap((value) =>
    value === null || value === undefined ? [] : [value],
  );
  return [...new Set(values)];
}

function isParameter(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  return (
    variableNamed(sourceCode, identifier)?.defs.some(
      ({ type }) => type === DefinitionType.Parameter,
    ) === true
  );
}

function callTaintSources(call: TSESTree.CallExpression, pathModule: ModuleBindings): Node[] {
  return importedCalleeName(call.callee, pathModule) === 'basename'
    ? []
    : [call.callee, ...call.arguments];
}

function operandSources(expression: Node): readonly Node[] {
  if (expression.type === AST_NODE_TYPES.MemberExpression) {
    return [expression.object];
  }
  if (expression.type === AST_NODE_TYPES.TemplateLiteral) {
    return expression.expressions;
  }
  if (
    expression.type === AST_NODE_TYPES.BinaryExpression ||
    expression.type === AST_NODE_TYPES.LogicalExpression
  ) {
    return [expression.left, expression.right];
  }
  if (expression.type === AST_NODE_TYPES.ConditionalExpression) {
    return [expression.consequent, expression.alternate];
  }
  return expression.type === AST_NODE_TYPES.SpreadElement ||
    expression.type === AST_NODE_TYPES.AwaitExpression
    ? [expression.argument]
    : [];
}

function taintSources(scope: Scope, expression: Node): readonly Node[] {
  const inner = unwrapOf(expression, CONTAINMENT_WRAPPERS);
  if (inner !== expression) {
    return [inner];
  }
  if (expression.type === AST_NODE_TYPES.Identifier) {
    return boundValues(scope.sourceCode, expression);
  }
  if (expression.type === AST_NODE_TYPES.CallExpression) {
    return callTaintSources(expression, scope.pathModule);
  }
  return operandSources(expression);
}

type Traced = { readonly node: Node; readonly dotFreeIsSafe: boolean };

function tracedSources(scope: Scope, { node, dotFreeIsSafe }: Traced): Traced[] {
  if (dotFreeIsSafe && removesEveryDot(node)) {
    return [];
  }
  const transforms =
    node.type === AST_NODE_TYPES.CallExpression || node.type === AST_NODE_TYPES.MemberExpression;
  const next = dotFreeIsSafe && !transforms && !dotsSurround(node);
  return taintSources(scope, node).map((source) => ({ node: source, dotFreeIsSafe: next }));
}

export function isTainted(scope: Scope, expression: Node, dotFreeIsSafe: boolean): boolean {
  const pending: Traced[] = [{ node: expression, dotFreeIsSafe }];
  for (const current of pending) {
    const { node } = current;
    if (node.type === AST_NODE_TYPES.Identifier && isParameter(scope.sourceCode, node)) {
      return true;
    }
    if (pending.length < MAX_TAINT_STEPS) {
      appendAll(pending, tracedSources(scope, current));
    }
  }
  return false;
}

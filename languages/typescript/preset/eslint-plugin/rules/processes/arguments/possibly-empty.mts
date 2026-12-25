import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { enclosingFunction } from '../../typed/syntax-views.mts';
import { callsMethodIn } from '../../loops/repeats/loop-names.mts';
import { isListing } from './list-sources.mts';

const { DefinitionType } = TSESLint.Scope;
const NARROWING = new Set(['filter', 'flatMap']);

function receiverOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const value = node.type === AST_NODE_TYPES.AwaitExpression ? node.argument : node;
  return value.type === AST_NODE_TYPES.CallExpression &&
    value.callee.type === AST_NODE_TYPES.MemberExpression
    ? value.callee.object
    : undefined;
}

function filtersOrLists(context: SourceContext, node: TSESTree.Node | undefined): boolean {
  return chainOf(node, receiverOf).some(
    (step) => callsMethodIn(step, NARROWING) || isListing(context, step),
  );
}

function constDeclarator(
  variable: TSESLint.Scope.Variable | undefined,
): TSESTree.VariableDeclarator | undefined {
  const definition = variable?.defs[0];
  return definition?.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier
    ? definition.node
    : undefined;
}

function scopeOf(context: SourceContext, node: TSESTree.Node): TSESTree.Node {
  return enclosingFunction(node) ?? context.sourceCode.ast;
}

export function possiblyEmptyList(context: SourceContext, node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.Identifier) {
    return filtersOrLists(context, node);
  }
  const variable = findVariable(context, node, node.name);
  const declarator = constDeclarator(variable);
  if (variable === undefined || declarator === undefined) {
    return false;
  }
  return (
    scopeOf(context, declarator) === scopeOf(context, node) &&
    filtersOrLists(context, declarator.init ?? undefined) &&
    variable.references.filter((reference) => reference.isRead()).length === 1
  );
}

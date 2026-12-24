import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../rules/typed/node-views.mts';
import { removingProperty } from '../support/objects.mts';
import { removingStatement, type FixPlan } from '../support/ranges.mts';

function isOptionsOfCall(object: TSESTree.ObjectExpression): boolean {
  return (
    object.parent.type === AST_NODE_TYPES.CallExpression && object.parent.arguments.includes(object)
  );
}

function optionFix(sourceCode: SourceCode, property: TSESTree.Property): FixPlan | undefined {
  const object = property.parent;
  return object.type === AST_NODE_TYPES.ObjectExpression && isOptionsOfCall(object)
    ? removingProperty(sourceCode, property)
    : undefined;
}

function statementFix(
  sourceCode: SourceCode,
  call: TSESTree.Node | undefined,
): FixPlan | undefined {
  return call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments.length === 1 &&
    call.parent.type === AST_NODE_TYPES.ExpressionStatement
    ? removingStatement(sourceCode, call.parent)
    : undefined;
}

export function retryFix(sourceCode: SourceCode, retry: TSESTree.Node): FixPlan | undefined {
  const { parent } = retry;
  if (parent?.type === AST_NODE_TYPES.Property && parent.value === retry && !parent.computed) {
    return optionFix(sourceCode, parent);
  }
  return statementFix(sourceCode, parent);
}

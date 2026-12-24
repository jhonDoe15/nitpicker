import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { CORE_RECIPES } from '../core-recipe-facts.mts';
import { coreRuleRecipe, type CorePlan, type CoreRequest } from '../core-rule-recipe.mts';
import { hasComment, isInStatementList, withOwnLines } from '../text-ranges.mts';
import { isInertValue } from './inert-values.mts';

const EFFECTS = 'the stored value may have effects, so removing it is for a person to decide';

function droppedInitializer(
  sourceCode: CoreRequest['sourceCode'],
  [start, init]: readonly [number, TSESTree.Expression],
): CorePlan {
  if (!isInertValue(init)) {
    return { declined: EFFECTS };
  }
  const range = { start, end: init.range[1] };
  return hasComment(sourceCode, range)
    ? { declined: 'a comment sits in the initializer' }
    : { edits: [{ ...range, text: '' }] };
}

function droppedAssignment(
  { text, sourceCode }: CoreRequest,
  { right }: TSESTree.AssignmentExpression,
  statement: TSESTree.ExpressionStatement,
): CorePlan {
  if (!isInStatementList(statement)) {
    return { declined: 'the assignment is the only statement of a branch or loop' };
  }
  if (!isInertValue(right)) {
    return { declined: EFFECTS };
  }
  const [start, end] = statement.range;
  return hasComment(sourceCode, { start, end })
    ? { declined: 'a comment sits in the assignment' }
    : { edits: [{ ...withOwnLines(text, { start, end }), text: '' }] };
}

function initialized(node: TSESTree.Node): readonly [number, TSESTree.Expression] | undefined {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id === node &&
    parent.init !== null
    ? [parent.id.range[1], parent.init]
    : undefined;
}

function isPlainStore(
  node: TSESTree.Node,
  parent: TSESTree.Node | undefined,
): parent is TSESTree.AssignmentExpression {
  return (
    parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.operator === '=' &&
    parent.left === node
  );
}

function droppedStore(request: CoreRequest): CorePlan {
  const { sourceCode, node } = request;
  const declarator = initialized(node);
  if (declarator !== undefined) {
    return droppedInitializer(sourceCode, declarator);
  }
  const { parent } = node;
  const statement = parent?.parent;
  return isPlainStore(node, parent) && statement?.type === AST_NODE_TYPES.ExpressionStatement
    ? droppedAssignment(request, parent, statement)
    : { declined: 'the store is not a plain assignment statement or declaration' };
}

export const uselessAssignmentRecipe = coreRuleRecipe(CORE_RECIPES.uselessAssignment, droppedStore);

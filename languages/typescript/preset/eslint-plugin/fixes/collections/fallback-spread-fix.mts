import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../rules/security/security-values.mts';
import { hasCommentIn, replacing, type FixPlan } from '../support/ranges.mts';
import { isScriptFile } from './support/script-files.mts';
import { canSpreadValue } from './support/spread-types.mts';
import { smallest } from '../../../../../../shared/lists/lists.mts';

export function fallbackSpreadFix(
  context: Context,
  spread: TSESTree.SpreadElement,
  logical: TSESTree.LogicalExpression,
): FixPlan | undefined {
  const { sourceCode } = context;
  const { left } = logical;
  const plain =
    spread.argument === logical &&
    left.type !== AST_NODE_TYPES.SequenceExpression &&
    !hasCommentIn(sourceCode, spread.range);
  if (!(plain && (isScriptFile(context.filename) || canSpreadValue(context, left)))) {
    return undefined;
  }
  const [, ...afterDots] = sourceCode.getTokens(spread);
  const start = smallest(afterDots.map((token) => token.range[0]));
  return replacing([start, spread.range[1]], sourceCode.getText(left));
}

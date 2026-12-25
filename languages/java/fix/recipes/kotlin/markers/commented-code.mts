import { commentedOutCode } from '../../../../adapters/kotlin/scan/rules/markers.mts';
import { kotlinRecipe } from '../shared/kotlin-recipe.mts';
import { removalSpan } from '../../shared/spans.mts';

export const commentedCodeRecipe = kotlinRecipe({
  id: 'kotlin-commented-out-code',
  rules: [{ tool: 'kotlin-source', rule: 'CommentedOutCode' }],
  where: 'both',
  find: (scanned) =>
    commentedOutCode(scanned)
      .filter(({ confident }) => confident)
      .map(({ offset, end }) => ({
        offset,
        edits: [removalSpan(scanned.source, offset, end)],
      })),
});

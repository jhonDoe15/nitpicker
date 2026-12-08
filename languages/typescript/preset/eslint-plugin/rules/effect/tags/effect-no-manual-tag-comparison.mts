import { EFFECT_DOCS, projectLibraries, whenEffect, type EffectRule } from '../effect-project.mts';
import type { LibraryChoices } from '../../typed/policy-views.mts';
import { catchHandlerOf, tagCheckOf, type TagCheck } from './tag-checks.mts';

type MessageId = 'manualTagComparison';

export function effectNoManualTagComparisonRule(libraries: LibraryChoices): EffectRule<MessageId> {
  return {
    meta: {
      type: 'suggestion',
      docs: {
        ...EFFECT_DOCS,
        description: 'Match tagged Effect values with Match or Predicate.isTagged, not _tag tests',
      },
      schema: [],
      messages: {
        manualTagComparison:
          'Testing `_tag` by hand skips the exhaustiveness check. Match on the tag with `Match.value(x).pipe(Match.tag("A", ...), Match.exhaustive)`, test one tag with `Predicate.isTagged(x, "A")`, or use the `$match` / `$is` helpers of a `Data.taggedEnum`. An exception fits only for data that does not come from Effect.',
      },
    },
    create: (context) =>
      whenEffect(context, libraries, () => {
        function check(node: TagCheck | undefined): void {
          if (node !== undefined && catchHandlerOf(node) === undefined) {
            context.report({ node, messageId: 'manualTagComparison' });
          }
        }
        return {
          BinaryExpression: (node) => {
            check(tagCheckOf(node));
          },
          SwitchStatement: (node) => {
            check(tagCheckOf(node));
          },
        };
      }),
  };
}

export const rule = effectNoManualTagComparisonRule(projectLibraries());

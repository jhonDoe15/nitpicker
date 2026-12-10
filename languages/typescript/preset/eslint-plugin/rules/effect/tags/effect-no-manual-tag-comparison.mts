import { EFFECT_DOCS, whenEffect, type EffectRule } from '../effect-project.mts';
import { perPolicyRule } from '../../typed/policy-views.mts';
import type { LibraryChoices } from '../../typed/policy-views.mts';
import { catchHandlerOf, onTagChecks } from './tag-checks.mts';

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
      whenEffect(context, libraries, () =>
        onTagChecks((node) => {
          if (catchHandlerOf(node) === undefined) {
            context.report({ node, messageId: 'manualTagComparison' });
          }
        }),
      ),
  };
}

export const rule = perPolicyRule(effectNoManualTagComparisonRule(undefined), (policy) =>
  effectNoManualTagComparisonRule(policy.libraries),
);

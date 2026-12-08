import {
  EFFECT_DOCS,
  projectLibraries,
  staticCallee,
  whenEffect,
  type EffectRule,
} from '../effect-project.mts';
import type { LibraryChoices } from '../../typed/policy-views.mts';
import { catchHandlerOf, tagCheckOf, type TagCheck } from './tag-checks.mts';

type MessageId = 'manualErrorTag';

export function effectNoManualErrorTagRule(libraries: LibraryChoices): EffectRule<MessageId> {
  return {
    meta: {
      type: 'suggestion',
      docs: {
        ...EFFECT_DOCS,
        description:
          'Recover from a tagged Effect error with catchTag, not a _tag test in catchAll',
      },
      schema: [],
      messages: {
        manualErrorTag:
          'This `Effect.{{method}}` handler tests the error `_tag` by hand. Recover from one tagged error with `Effect.catchTag("Tag", ...)` or from several with `Effect.catchTags({ ... })`, so the handled errors leave the error type and the rest keep flowing.',
      },
    },
    create: (context) =>
      whenEffect(context, libraries, () => {
        function check(node: TagCheck | undefined): void {
          const handler = node && catchHandlerOf(node);
          const method = handler && staticCallee(handler)?.method;
          if (node !== undefined && method !== undefined) {
            context.report({ node, messageId: 'manualErrorTag', data: { method } });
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

export const rule = effectNoManualErrorTagRule(projectLibraries());

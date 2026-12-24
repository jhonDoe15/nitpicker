import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { EFFECT_DOCS, staticCallee, whenEffect, type EffectRule } from '../effect-project.mts';
import { perPolicyRule } from '../../typed/policy-views.mts';
import type { LibraryChoices } from '../../typed/policy-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';

type MessageId = 'manualTaggedConstruction';

const PATTERN_OWNERS = new Set(['Match']);

function literalTag(node: TSESTree.ObjectExpression): TSESTree.Property | undefined {
  return node.properties.find(
    (property): property is TSESTree.Property =>
      property.type === AST_NODE_TYPES.Property &&
      !property.computed &&
      ((property.key.type === AST_NODE_TYPES.Identifier && property.key.name === '_tag') ||
        (property.key.type === AST_NODE_TYPES.Literal && property.key.value === '_tag')) &&
      property.value.type === AST_NODE_TYPES.Literal &&
      typeof property.value.value === 'string',
  );
}

const PATTERN_PARTS = new Set<string>([
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.Property,
]);

function isMatchPattern(node: TSESTree.Node): boolean {
  const holder = ancestorsOf(node).find((ancestor) => !PATTERN_PARTS.has(ancestor.type));
  const owner =
    holder?.type === AST_NODE_TYPES.CallExpression ? staticCallee(holder)?.owner : undefined;
  return owner !== undefined && PATTERN_OWNERS.has(owner);
}

export function effectNoManualTaggedConstructionRule(
  libraries: LibraryChoices,
): EffectRule<MessageId> {
  return {
    meta: {
      type: 'suggestion',
      docs: {
        ...EFFECT_DOCS,
        description: 'Build tagged Effect values with their constructors, not { _tag } literals',
      },
      schema: [],
      messages: {
        manualTaggedConstruction:
          'This object literal writes `_tag: "{{tag}}"` by hand, so nothing checks its other fields or keeps it in step with the type. Build it with the constructor of its type: a `Schema.TaggedClass` or `Schema.TaggedError`, a `Data.TaggedError` or `Data.TaggedClass`, or a `Data.taggedEnum` case. Patterns passed to `Match.when` are fine.',
      },
    },
    create: (context) =>
      whenEffect(context, libraries, () => ({
        ObjectExpression(node) {
          const tag = literalTag(node);
          if (
            tag !== undefined &&
            !isMatchPattern(node) &&
            tag.value.type === AST_NODE_TYPES.Literal
          ) {
            context.report({
              node: tag,
              messageId: 'manualTaggedConstruction',
              data: { tag: String(tag.value.value) },
            });
          }
        },
      })),
  };
}

export const rule = perPolicyRule(effectNoManualTaggedConstructionRule(undefined), (policy) =>
  effectNoManualTaggedConstructionRule(policy.libraries),
);

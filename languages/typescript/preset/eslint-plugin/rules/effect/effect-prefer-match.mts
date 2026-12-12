import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { EFFECT_DOCS, whenEffect, type EffectRule } from './effect-project.mts';
import { perPolicyRule } from '../typed/policy-views.mts';
import type { LibraryChoices } from '../typed/policy-views.mts';

type MessageId = 'preferMatch';
type Context = Parameters<EffectRule<MessageId>['create']>[0];

function isLiteral(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Literal && node.value !== null && typeof node.value !== 'object'
  );
}

function subjectOf(context: Context, test: TSESTree.Expression): string | undefined {
  if (test.type !== AST_NODE_TYPES.BinaryExpression || test.operator !== '===') {
    return undefined;
  }
  const { left, right } = test;
  if (isLiteral(right)) {
    return context.sourceCode.getText(left);
  }
  return isLiteral(left) ? context.sourceCode.getText(right) : undefined;
}

function chainedSubject(
  context: Context,
  node: TSESTree.ConditionalExpression,
): string | undefined {
  const subject = subjectOf(context, node.test);
  const next = node.alternate;
  const chained =
    subject !== undefined &&
    next.type === AST_NODE_TYPES.ConditionalExpression &&
    subjectOf(context, next.test) === subject;
  return chained ? subject : undefined;
}

export function effectPreferMatchRule(libraries: LibraryChoices): EffectRule<MessageId> {
  return {
    meta: {
      type: 'suggestion',
      docs: {
        ...EFFECT_DOCS,
        description: 'Use Match.value for a chain of ternaries over one value in Effect code',
      },
      schema: [],
      messages: {
        preferMatch:
          'This chain of ternaries compares `{{subject}}` with one literal after another. Write it with `Match.value({{subject}}).pipe(Match.when("a", ...), Match.when("b", ...), Match.orElse(...))`, or `Match.exhaustive` when every value is listed, so each case reads on its own line.',
      },
    },
    create: (context) =>
      whenEffect(context, libraries, () => ({
        ConditionalExpression(node) {
          const inChain =
            node.parent.type === AST_NODE_TYPES.ConditionalExpression &&
            node.parent.alternate === node &&
            chainedSubject(context, node.parent) !== undefined;
          const subject = inChain ? undefined : chainedSubject(context, node);
          if (subject !== undefined) {
            context.report({ node, messageId: 'preferMatch', data: { subject } });
          }
        },
      })),
  };
}

export const rule = perPolicyRule(effectPreferMatchRule(undefined), (policy) =>
  effectPreferMatchRule(policy.libraries),
);

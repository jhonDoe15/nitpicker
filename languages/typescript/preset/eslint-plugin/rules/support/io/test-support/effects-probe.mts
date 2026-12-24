import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { callEffects, chainOuterCall, describePath, ioKind, ioEffect } from '../../io-effects.mts';

export const effectsProbe: TSESLint.RuleModule<'effect'> = {
  meta: { type: 'problem', schema: [], messages: { effect: '{{tags}}: {{path}}' } },
  create(context) {
    function check(node: TSESTree.CallExpression | TSESTree.TaggedTemplateExpression) {
      const effect = ioEffect(node, context);
      const outer = chainOuterCall(node);
      if (effect === undefined || (outer && ioKind(outer, context) === effect.kind)) {
        return;
      }
      const tags = [...callEffects(node, context).keys()].join();
      context.report({
        node,
        messageId: 'effect',
        data: { tags, path: describePath(effect.path) },
      });
    }
    return { CallExpression: check, TaggedTemplateExpression: check };
  },
};

type Expected = {
  readonly code: string;
  readonly errors: {
    readonly messageId: 'effect';
    readonly data: { readonly tags: string; readonly path: string };
  }[];
};

export function effects(code: string, ...found: readonly (readonly [string, string])[]): Expected {
  const errors = found.map(([tags, path]) => ({
    messageId: 'effect' as const,
    data: { tags, path },
  }));
  return { code, errors };
}

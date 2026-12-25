import type { TSESLint } from '@typescript-eslint/utils';

type Docs = { readonly description: string; readonly requiresTypeChecking: boolean };

export function engineOnlyRule(description: string): TSESLint.RuleModule<never, [], Docs> {
  return {
    meta: {
      type: 'suggestion',
      docs: { description, requiresTypeChecking: true },
      schema: [],
      messages: {},
    },
    create: () => ({}),
  };
}

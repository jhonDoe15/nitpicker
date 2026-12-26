import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { IO_FILES, IO_STORE } from '../../../test-support/projects/io-store-fixture.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { methodsReached } from '../io-effects.mts';

const probe: TSESLint.RuleModule<'reached'> = {
  meta: { type: 'problem', schema: [], messages: { reached: '{{methods}}' } },
  create(context) {
    return {
      'ExpressionStatement > *'(node: TSESTree.Node) {
        const methods = [...methodsReached(node, context)].join();
        context.report({ node, messageId: 'reached', data: { methods } });
      },
    };
  },
};

function reached(methods: string) {
  return { errors: [{ messageId: 'reached' as const, data: { methods } }] };
}

const HEADER = "import { loadRow } from './store';\ndeclare const unknown: any;\nlet id = 'a';\n";
const { tester, typed } = typedIoProject('io-methods-reached', IO_STORE, IO_FILES);

tester.runWithoutEngine('methods reached with types', probe, {
  valid: [],
  invalid: [
    { ...typed(`${HEADER}loadRow(id);`), ...reached('query') },
    { ...typed(`${HEADER}loadRow;`), ...reached('query') },
    { ...typed(`${HEADER}unknown.send(id);`), ...reached('') },
    { ...typed(`${HEADER}id;`), ...reached('') },
  ],
});

typescriptRuleTester().runWithoutEngine('methods reached without types', probe, {
  valid: [],
  invalid: [{ code: 'loadRow(id);', ...reached('') }],
});

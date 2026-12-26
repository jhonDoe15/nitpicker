import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../../rules/modules/no-comments.mts';

const comment = [{ messageId: 'comment' }];

typescriptRuleTester().run('no-comments: comments between tokens that stay apart', rule, {
  valid: [],
  invalid: [
    {
      code: 'const a = [1/* n */, 2];\n',
      errors: comment,
      output: 'const a = [1, 2];\n',
    },
    {
      code: 'const a = [1/* n */ , 2];\n',
      errors: comment,
      output: 'const a = [1 , 2];\n',
    },
  ],
});

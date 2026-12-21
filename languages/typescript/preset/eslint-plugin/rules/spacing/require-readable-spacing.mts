import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { spacingSites } from './spacing-sites.mts';
import type { Boundary } from '../../../../../../shared/conventions/spacing/spacing-boundary.mts';

type Docs = { readonly requiresTypeChecking: boolean };
type Context = Readonly<TSESLint.RuleContext<Boundary, []>>;

const DECLARATION_FILE = /\.d\.[cm]?ts$/u;
const ADVICE =
  'A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.';

function checkStatements(
  context: Context,
  statements: readonly TSESTree.Node[],
  topLevel: boolean,
): void {
  const { lines } = context.sourceCode;
  const comments = context.sourceCode.getAllComments();
  for (const { next, boundary, blank, lineStart } of spacingSites(
    { lines, comments },
    statements,
    topLevel,
  )) {
    if (!blank) {
      context.report({
        node: next,
        messageId: boundary,
        fix: (fixer) => fixer.insertTextBeforeRange([lineStart, lineStart], '\n'),
      });
    }
  }
}

export const rule: TSESLint.RuleModule<Boundary, [], Docs> = {
  meta: {
    type: 'layout',
    fixable: 'whitespace',
    docs: {
      description:
        'Separate declarations, multi-line bindings, control flow and blocks with a blank line',
      requiresTypeChecking: false,
    },
    schema: [],
    messages: {
      afterBlock: `Add a blank line after the block that ends on the line above. ${ADVICE}`,
      afterImports: `Add a blank line between the imports and the code after them. ${ADVICE}`,
      controlFlow: `Add a blank line before this control-flow statement. ${ADVICE}`,
      declaration: `Add a blank line between these top-level declarations. ${ADVICE}`,
      multilineBinding: `Add a blank line around a binding that spans several lines. ${ADVICE}`,
    },
  },
  create(context) {
    if (DECLARATION_FILE.test(context.filename)) {
      return {};
    }
    return {
      Program(node) {
        checkStatements(context, node.body, true);
      },
      BlockStatement(node) {
        checkStatements(context, node.body, false);
      },
      StaticBlock(node) {
        checkStatements(context, node.body, false);
      },
      SwitchCase(node) {
        checkStatements(context, node.consequent, false);
      },
    };
  },
};

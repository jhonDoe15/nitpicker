import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { unwrapped, type Context } from '../../security/security-values.mts';
import { queryScope } from '../query-chains.mts';
import { isBounded, isRuntimeArray } from './array-bounds.mts';
import { arraySinks, IN } from './array-sinks.mts';
import { isLimitedList } from './sources/limited-lists.mts';

const NAME_LENGTH = 30;
const LIMIT =
  'PostgreSQL takes at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account';
const EXCEPTION =
  'An exception fits only an array that its callers bound, such as a request field with a maximum length.';

function arrayName(context: Context, node: TSESTree.Node): string {
  const text = context.sourceCode.getText(unwrapped(node));
  return text.length > NAME_LENGTH || text.includes('\n') ? 'this array' : text;
}

export const rule: TSESLint.RuleModule<'inList' | 'insertRows', readonly []> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow a runtime array expanded into an SQL in list or multi-row insert with no empty check, size check or chunking',
    },
    schema: [],
    messages: {
      inList: `{{name}} goes into the in list as one bound parameter per element: an empty array renders in (), a syntax error, and ${LIMIT}. Return early when it is empty and send the whole array as one parameter (sql\`id = any(\${ids}::uuid[])\`), or split it with the project's chunking helper. ${EXCEPTION}`,
      insertRows: `{{name}} is inserted as one multi-row statement that spends a bound parameter on every column of every row: an empty array fails, and ${LIMIT}. Return early when it is empty and insert in chunks with the project's chunking helper (for (const rows of chunk(items, 1000))). ${EXCEPTION}`,
    },
  },
  create(context) {
    const scope = queryScope(context);
    return {
      CallExpression(node) {
        const unbounded = arraySinks(scope, node).filter(
          ({ kind, array }) =>
            isRuntimeArray(context, array, { needsEvidence: kind !== IN }) &&
            !isBounded(context, node, array) &&
            !isLimitedList(scope, array),
        );
        for (const { kind, array } of unbounded) {
          context.report({
            node: array,
            messageId: kind === IN ? 'inList' : 'insertRows',
            data: { name: arrayName(context, array) },
          });
        }
      },
    };
  },
};

import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { unwrapped, type Context } from '../../security/security-values.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { nameOf } from '../../typed/node-views.mts';
import type { ChainScope } from '../chains/chain-libraries.mts';
import { constInit } from './sources/chunks.mts';
import { queryScope } from '../query-chains.mts';
import { isBounded, isRuntimeArray, type Evidence } from './array-bounds.mts';
import { arraySinks, IN, type ArraySink } from './array-sinks.mts';
import { isListOfChoices } from './element-types.mts';
import { limitedParts } from './sources/limited-lists.mts';

const NAME_LENGTH = 30;
const MAX_SOURCES = 20;
const LIMIT =
  'PostgreSQL takes at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account';
const EXCEPTION =
  'An exception fits only an array that its callers bound, such as a request field with a maximum length.';

function arrayName(context: Context, node: TSESTree.Node): string {
  const text = context.sourceCode.getText(unwrapped(node));
  return text.length > NAME_LENGTH || text.includes('\n') ? 'this array' : text;
}

function isNothing(node: TSESTree.Node): boolean {
  return (
    nameOf(node) === 'undefined' || (node.type === AST_NODE_TYPES.Literal && node.value === null)
  );
}

function choicesOf(node: TSESTree.Node | undefined): readonly TSESTree.Node[] | undefined {
  if (node?.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  if (node?.type === AST_NODE_TYPES.LogicalExpression) {
    return node.operator === '&&' ? [node.right] : [node.left, node.right];
  }
  return undefined;
}

type Source = { readonly node: TSESTree.Node; readonly evidence: Evidence };

function isSettled(
  { context }: ChainScope,
  call: TSESTree.CallExpression,
  { node, evidence }: Source,
): boolean {
  return (
    isNothing(node) ||
    !isRuntimeArray(context, node, evidence) ||
    isBounded(context, call, node) ||
    isListOfChoices(context, node)
  );
}

function sourcesBehind(
  scope: ChainScope,
  call: TSESTree.CallExpression,
  source: Source,
): readonly Source[] | undefined {
  const { node, evidence } = source;
  const choices = choicesOf(node);
  if (choices !== undefined) {
    return choices.map((choice) => ({ node: choice, evidence }));
  }
  if (isSettled(scope, call, source)) {
    return [];
  }
  const init = node.type === AST_NODE_TYPES.Identifier ? constInit(scope.context, node) : undefined;
  const parts = limitedParts(scope, node) ?? choicesOf(init);
  return parts?.map((part) => ({ node: part, evidence: 'spread' }));
}

function isUnbounded(scope: ChainScope, call: TSESTree.CallExpression, sink: ArraySink): boolean {
  const pending: Source[] = [{ node: sink.array, evidence: sink.kind === IN ? 'value' : 'rows' }];
  for (const source of pending) {
    const behind = sourcesBehind(scope, call, { ...source, node: unwrapped(source.node) });
    if (behind === undefined || pending.length > MAX_SOURCES) {
      return true;
    }
    appendAll(pending, behind);
  }
  return false;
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
      inList: `{{name}} goes into the query as one bound parameter per element: an empty array renders in (), a syntax error, and ${LIMIT}. Return early when it is empty and send the whole array as one parameter (sql\`id = any(\${ids}::uuid[])\`), or split it with the project's chunking helper. ${EXCEPTION}`,
      insertRows: `{{name}} is inserted as one multi-row statement that spends a bound parameter on every column of every row: an empty array fails, and ${LIMIT}. Return early when it is empty and insert in chunks with the project's chunking helper (for (const rows of chunk(items, 1000))). ${EXCEPTION}`,
    },
  },
  create(context) {
    const scope = queryScope(context);
    return {
      CallExpression(node) {
        const unbounded = arraySinks(scope, node).filter((sink) => isUnbounded(scope, node, sink));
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

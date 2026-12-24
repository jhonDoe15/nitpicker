import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant } from '../../analysis/constant-resolution.mts';
import type { Context } from '../../security/security-values.mts';
import { unwrapAwait } from '../../typed/node-views.mts';
import { calleeName } from '../../typed/syntax-views.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;

const MANY_PARTS = new Set(['chunks', 'chunked', 'batches', 'batched']);
const PART_WORDS = new Set([...MANY_PARTS, 'chunk', 'batch']);
const JOINING_VERBS = new Set(['merge', 'join', 'concat', 'combine', 'flatten', 'unchunk']);
const FETCHING_VERBS = new Set([
  'get',
  'fetch',
  'find',
  'load',
  'read',
  'query',
  'next',
  'take',
  'claim',
  'receive',
  'poll',
  'pull',
  'dequeue',
  'pop',
  'current',
]);
const LABEL_WORDS = new Set(['id', 'key', 'name', 'number', 'index', 'size', 'count', 'label']);

function wordsOfCall(node: TSESTree.Node | undefined): readonly string[] {
  return node?.type === AST_NODE_TYPES.CallExpression ? wordsOf(calleeName(node.callee)) : [];
}

function splitsIntoParts(call: TSESTree.Node | undefined): boolean {
  const words = wordsOfCall(call);
  if (words.some((word) => JOINING_VERBS.has(word))) {
    return false;
  }
  return (
    words.some((word) => MANY_PARTS.has(word)) ||
    (words.some((word) => PART_WORDS.has(word)) && !words.some((word) => FETCHING_VERBS.has(word)))
  );
}

export function makesParts(node: TSESTree.Node): boolean {
  const words = wordsOfCall(node);
  return words.some((word) => PART_WORDS.has(word)) && !LABEL_WORDS.has(words.at(-1) ?? '');
}

export function holdsParts(node: TSESTree.Node, context: Context): boolean {
  const target = unwrapAwait(node);
  if (target === undefined || splitsIntoParts(target)) {
    return target !== undefined;
  }
  const last = wordsOf(calleeName(target)).at(-1);
  return (
    (last !== undefined && MANY_PARTS.has(last)) ||
    (target.type === AST_NODE_TYPES.Identifier && splitsIntoParts(resolveConstant(context, target)))
  );
}

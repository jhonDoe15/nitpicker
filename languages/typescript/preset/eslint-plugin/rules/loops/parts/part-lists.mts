import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, soleDefinition } from '../../analysis/constant-resolution.mts';
import type { Context } from '../../security/security-values.mts';
import { unwrapAwait } from '../../typed/node-views.mts';
import { calleeName, TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';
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
const LABEL_WORDS = new Set<string | undefined>([
  'id',
  'key',
  'name',
  'number',
  'index',
  'size',
  'count',
  'label',
  'row',
  'item',
  'record',
  'entity',
]);

function wordsOfCall(node: TSESTree.Node | undefined): readonly string[] {
  return node?.type === AST_NODE_TYPES.CallExpression ? wordsOf(calleeName(node.callee)) : [];
}

function isPageIterator(call: TSESTree.Node | undefined): boolean {
  const callee = call?.type === AST_NODE_TYPES.CallExpression ? call.callee : undefined;
  return (
    callee?.type === AST_NODE_TYPES.MemberExpression &&
    calleeName(callee) === 'iterator' &&
    calleeName(callee.object) === 'paginate'
  );
}

function splitsIntoParts(call: TSESTree.Node | undefined): boolean {
  const words = wordsOfCall(call);
  if (words.some((word) => JOINING_VERBS.has(word))) {
    return false;
  }
  return (
    isPageIterator(call) ||
    words.some((word) => MANY_PARTS.has(word)) ||
    (words.some((word) => PART_WORDS.has(word)) && !words.some((word) => FETCHING_VERBS.has(word)))
  );
}

export function makesParts(node: TSESTree.Node): boolean {
  const words = wordsOfCall(node);
  const named = [words.at(0), words.at(-1)].some((word) => PART_WORDS.has(word ?? ''));
  const given = node.type === AST_NODE_TYPES.CallExpression && node.arguments.length > 0;
  return given && named && !LABEL_WORDS.has(words.at(-1));
}

function keptValue(name: TSESTree.Identifier, context: Context): TSESTree.Node | undefined {
  const definition = soleDefinition(context, name);
  const rewritten = findVariable(context, name, name.name)?.references.some(
    (reference) => reference.isWrite() && reference.init !== true,
  );
  if (definition?.type !== TSESLint.Scope.DefinitionType.Variable || rewritten === true) {
    return undefined;
  }
  const { init } = definition.node;
  const awaited = init === null ? undefined : unwrapAwait(unwrapOf(init, TYPE_WRAPPERS));
  return awaited === undefined ? undefined : unwrapOf(awaited, TYPE_WRAPPERS);
}

export function holdsParts(node: TSESTree.Node, context: Context): boolean {
  const target = unwrapAwait(node);
  if (target === undefined || splitsIntoParts(target)) {
    return target !== undefined;
  }
  const last = wordsOf(calleeName(target)).at(-1);
  return (
    (last !== undefined && MANY_PARTS.has(last)) ||
    (target.type === AST_NODE_TYPES.Identifier && splitsIntoParts(keptValue(target, context)))
  );
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calleeNameOf } from '../typed/syntax-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { chainEnd } from '../../../../../../shared/traversal.mts';
import { keyName } from './shapes.mts';

const FASTIFY_OPTIONS = new Set<string | undefined>([
  'preHandler',
  'onRequest',
  'preValidation',
  'preParsing',
  'beforeHandler',
]);

export function middlewareName(node: TSESTree.Node): string | undefined {
  const called = chainEnd(node, (current) =>
    current.type === AST_NODE_TYPES.CallExpression ? current.callee : undefined,
  );
  return calleeNameOf(called);
}

function nestedItems(item: TSESTree.Node): TSESTree.Node[] | undefined {
  if (item.type === AST_NODE_TYPES.ArrayExpression) {
    return item.elements.filter((element) => element !== null);
  }
  if (item.type === AST_NODE_TYPES.ObjectExpression) {
    return item.properties
      .filter((property) => property.type === AST_NODE_TYPES.Property)
      .filter((property) => FASTIFY_OPTIONS.has(keyName(property)))
      .map((property) => property.value);
  }
  return undefined;
}

export function middlewareIn(arg: TSESTree.Node): string[] {
  const names: string[] = [];
  const pending = [arg];
  for (const item of pending) {
    const nested = nestedItems(item);
    const name = nested === undefined ? middlewareName(item) : undefined;
    appendAll(pending, nested ?? []);
    if (name !== undefined) {
      names.push(name);
    }
  }
  return names;
}

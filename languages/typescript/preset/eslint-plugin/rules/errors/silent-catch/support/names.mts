import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../lifecycles/scope/close-scopes.mts';
import { isNode } from '../../../typed/node-views.mts';
import { depthFirst, objectChildren } from '../../../../../../../../shared/traversal.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../../typed/syntax-views.mts';

const LOG_WORD = /^(?:sys)?log(?:s|ger|gers|ging)?$/u;
const WORD = /[A-Z]+(?![a-z])|[A-Z]?[a-z]+/gu;

export function unwrap(node: TSESTree.Node): TSESTree.Node {
  return unwrapOf(node, TYPE_WRAPPERS);
}

export function memberName(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.MemberExpression && !node.computed
    ? node.property.name
    : undefined;
}

function calledBy(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.CallExpression ? unwrap(node.callee) : undefined;
}

export function lastName(node: TSESTree.Node): string | undefined {
  const value = chainEnd(unwrap(node), calledBy);
  return value.type === AST_NODE_TYPES.Identifier ? value.name : memberName(value);
}

const FAILING: ReadonlySet<string> = new Set(['fail', 'failed', 'failure', 'error', 'errored']);
const DENYING: ReadonlySet<string> = new Set(['no', 'not', 'without']);
const SETTING: ReadonlySet<string> = new Set([
  'default',
  'defaults',
  'fallback',
  'max',
  'limit',
  'ignore',
  'ignored',
]);

function wordsOf(text: string): string[] {
  return (text.match(WORD) ?? []).map((word) => word.toLowerCase());
}

export function saysFailure(text: string): boolean {
  const words = wordsOf(text);
  return words.some((word) => FAILING.has(word)) && !words.some((word) => DENYING.has(word));
}

export function isFailureName(name: string): boolean {
  return saysFailure(name) && !wordsOf(name).some((word) => SETTING.has(word));
}

export function namesLog(receiver: string): boolean {
  return (receiver.match(WORD) ?? []).some((word) => LOG_WORD.test(word.toLowerCase()));
}

export function subtree(root: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst<object>(root, objectChildren)].filter((node) => isNode(node));
}

function patternParts(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ObjectPattern) {
    return node.properties.map((item) =>
      item.type === AST_NODE_TYPES.Property ? item.value : item,
    );
  }
  if (node.type === AST_NODE_TYPES.ArrayPattern) {
    return node.elements.flatMap((element) => (element ? [element] : []));
  }
  if (node.type === AST_NODE_TYPES.AssignmentPattern) {
    return [node.left];
  }
  return node.type === AST_NODE_TYPES.RestElement ? [node.argument] : [];
}

export function patternNames(pattern: TSESTree.Node | undefined): string[] {
  const names: string[] = [];
  const pending = [pattern].filter((each) => each !== undefined);
  for (const node of pending) {
    if (node.type === AST_NODE_TYPES.Identifier) {
      names.push(node.name);
    }
    for (const part of patternParts(node)) {
      pending.push(part);
    }
  }
  return names;
}

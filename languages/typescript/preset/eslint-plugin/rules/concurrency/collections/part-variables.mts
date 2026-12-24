import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode } from '../../analysis/constant-resolution.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { ancestorsOf, contains } from '../../typed/node-views.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { skipped } from '../io-origin.mts';
import { calledName, CHUNKERS, countOf, numeric, resolvedValue } from './fixed-collections.mts';

type Part = { readonly parts: TSESTree.Node; readonly loop: TSESTree.Node };

const wordsOf: (name: string) => string[] = untypedWordsOf;
const { DefinitionType } = TSESLint.Scope;
const PART_WORDS = new Set(['chunk', 'chunks', 'chunked', 'batch', 'batches']);
const JOINING_WORDS = new Set(['merge', 'join', 'concat', 'combine', 'flatten', 'unchunk']);
const TAKES_ONE = new Set(['shift', 'pop']);
const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);

export function enclosingLoopStatement(node: TSESTree.Node): TSESTree.Node | undefined {
  const found = ancestorsOf(node).find(({ type }) => LOOPS.has(type) || type.includes('Function'));
  return found !== undefined && LOOPS.has(found.type) ? found : undefined;
}

function isPartName(name: string): boolean {
  const words = wordsOf(name);
  return (
    CHUNKERS.has(name) ||
    (words.some((word) => PART_WORDS.has(word)) && !words.some((word) => JOINING_WORDS.has(word)))
  );
}

function isSize(context: Context, node: TSESTree.Node): boolean {
  const value = resolvedValue(context, node);
  return (
    !isFunctionNode(value) &&
    value?.type !== AST_NODE_TYPES.ArrayExpression &&
    countOf(context, value)
  );
}

function getsSize(context: Context, call: TSESTree.CallExpression): boolean {
  const [first, ...others] = call.arguments;
  if (others.length > 0) {
    return others.some((argument) => isSize(context, argument));
  }
  return (
    first !== undefined &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    numeric(context, first)
  );
}

function makesParts(context: Context, node: TSESTree.Node): boolean {
  const target = resolvedValue(context, node);
  return (
    target?.type === AST_NODE_TYPES.CallExpression &&
    isPartName(calledName(target) ?? '') &&
    getsSize(context, target)
  );
}

function entriesOwner(node: TSESTree.Node): TSESTree.Node | undefined {
  const target = skipped(node);
  return target.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(target.callee) === 'entries'
    ? target.callee.object
    : undefined;
}

function readList(
  { id }: TSESTree.VariableDeclarator,
  name: TSESTree.Node,
  list: TSESTree.Node,
): TSESTree.Node | undefined {
  if (id.type === AST_NODE_TYPES.Identifier) {
    return list;
  }
  const isValue = id.type === AST_NODE_TYPES.ArrayPattern && id.elements[1] === name;
  return isValue ? entriesOwner(list) : undefined;
}

function loopPart(context: Context, identifier: TSESTree.Identifier): Part | undefined {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  if (definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const { parent } = definition.node;
  const loop = parent.parent;
  if (loop.type !== AST_NODE_TYPES.ForOfStatement || loop.left !== parent) {
    return undefined;
  }
  const parts = readList(definition.node, definition.name, loop.right);
  return parts && { parts, loop };
}

function partSource(target: TSESTree.Node): TSESTree.Node | undefined {
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return target.computed && memberName(target) === undefined ? target.object : undefined;
  }
  return target.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.MemberExpression &&
    TAKES_ONE.has(memberName(target.callee) ?? '')
    ? target.callee.object
    : undefined;
}

function readPart(target: TSESTree.Node): Part | undefined {
  const parts = partSource(target);
  const loop = parts && enclosingLoopStatement(target);
  return parts === undefined || loop === undefined ? undefined : { parts, loop };
}

export function isPartOfList(context: Context, target: TSESTree.Node, at: TSESTree.Node): boolean {
  const part =
    target.type === AST_NODE_TYPES.Identifier ? loopPart(context, target) : readPart(target);
  return part !== undefined && contains(part.loop, at) && makesParts(context, part.parts);
}

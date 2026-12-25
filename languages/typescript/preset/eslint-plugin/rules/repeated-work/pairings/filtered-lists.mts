import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calledMember,
  constDeclarator,
  memberName,
  someNode,
} from '../../collections/costly-forms/repeated-runs.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../typed/syntax-views.mts';
import { lengthsMatch } from './guards/list-lengths.mts';

const KEEPING_STEPS = new Set(['map', 'slice', 'toReversed', 'toSorted']);

function sourceOf(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  const held =
    value.type === AST_NODE_TYPES.Identifier ? constDeclarator(sourceCode, value) : undefined;
  return held?.init ? unwrapped(held.init) : value;
}

export function filterOf(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): TSESTree.CallExpression | undefined {
  const pending = [sourceOf(sourceCode, node)];
  for (const value of pending) {
    if (value.type !== AST_NODE_TYPES.CallExpression) {
      return undefined;
    }
    const member = calledMember(value);
    const name = member === undefined ? undefined : memberName(member);
    if (name === 'filter') {
      return value;
    }
    if (member === undefined || !KEEPING_STEPS.has(name ?? '')) {
      return undefined;
    }
    pending.push(sourceOf(sourceCode, member.object));
  }
  return undefined;
}

function initializerReads(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  other: TSESTree.Node,
): boolean {
  const value = unwrapped(node);
  const name = unwrapped(other);
  if (value.type !== AST_NODE_TYPES.Identifier || name.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const declarator = variableNamed(sourceCode, value)?.defs[0]?.node;
  return (
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.init !== null &&
    someNode(
      declarator.init,
      (child) => child.type === AST_NODE_TYPES.Identifier && child.name === name.name,
    )
  );
}

function repeatsList(list: TSESTree.Node, other: TSESTree.Node): boolean {
  const value = unwrapped(list);
  const name = nameOf(unwrapped(other));
  const spread = value.type === AST_NODE_TYPES.ArrayExpression ? value.elements : [];
  return (
    name !== undefined &&
    spread.some(
      (item) => item?.type === AST_NODE_TYPES.SpreadElement && nameOf(item.argument) === name,
    )
  );
}

function derivedFrom(sourceCode: SourceCode, first: TSESTree.Node, second: TSESTree.Node): boolean {
  return [
    [first, second],
    [second, first],
  ].some(
    ([list, other]) =>
      list !== undefined &&
      other !== undefined &&
      (initializerReads(sourceCode, list, other) || repeatsList(list, other)),
  );
}

function filterText(sourceCode: SourceCode, call: TSESTree.CallExpression): string {
  return call.arguments
    .map((argument) => sourceCode.getText(argument).replaceAll(/\s+/gu, ''))
    .join();
}

type Pair = readonly [TSESTree.Node, TSESTree.Node];

const EQUAL: ReadonlySet<string> = new Set(['===']);

export function filteredOneSide(
  sourceCode: SourceCode,
  [first, second]: Pair,
  at: TSESTree.Node,
): TSESTree.Node | undefined {
  if (derivedFrom(sourceCode, first, second)) {
    return undefined;
  }
  const firstFilter = filterOf(sourceCode, first);
  const secondFilter = filterOf(sourceCode, second);
  if (firstFilter !== undefined && secondFilter !== undefined) {
    const same = filterText(sourceCode, firstFilter) === filterText(sourceCode, secondFilter);
    return same ? undefined : first;
  }
  if (lengthsMatch(sourceCode, { pair: [first, second], matching: EQUAL }, at)) {
    return undefined;
  }
  if (firstFilter !== undefined) {
    return first;
  }
  return secondFilter === undefined ? undefined : second;
}

const TABLE_NAME = /^[A-Z][A-Z\d_]*$/u;

export function isFixedTable(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    (value.type === AST_NODE_TYPES.Identifier && TABLE_NAME.test(value.name)) ||
    sourceOf(sourceCode, value).type === AST_NODE_TYPES.ArrayExpression
  );
}

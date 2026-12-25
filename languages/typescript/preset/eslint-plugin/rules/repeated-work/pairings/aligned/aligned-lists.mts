import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calledMember, memberName } from '../../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { constantInitializer } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction, unwrapped } from '../../../typed/syntax-views.mts';

const MAX_LINKS = 3;

const KEEPING_STEPS = new Set(['map', 'join', 'split', 'trim']);

type Link = { readonly node: TSESTree.Node; readonly links: number };

function initializerLink(
  sourceCode: SourceCode,
  name: TSESTree.Identifier,
  links: number,
): Link | undefined {
  const init = links < MAX_LINKS ? constantInitializer(sourceCode, name) : undefined;
  return init === undefined ? undefined : { node: init, links: links + 1 };
}

function mapsOver(callee: TSESTree.Node, origin: string): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee) === 'map' &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === origin
  );
}

function calledOn({
  callee,
  arguments: given,
}: TSESTree.CallExpression): TSESTree.Node | undefined {
  if (callee.type === AST_NODE_TYPES.MemberExpression) {
    return KEEPING_STEPS.has(String(memberName(callee))) ? callee.object : undefined;
  }
  return given.length === 1 ? given[0] : undefined;
}

function nextLink(sourceCode: SourceCode, value: TSESTree.Node, links: number): Link | undefined {
  if (value.type === AST_NODE_TYPES.Identifier) {
    return initializerLink(sourceCode, value, links);
  }
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return { node: value.argument, links };
  }
  const node = value.type === AST_NODE_TYPES.CallExpression ? calledOn(value) : undefined;
  return node === undefined ? undefined : { node, links };
}

function follows(sourceCode: SourceCode, start: TSESTree.Node, origin: string): boolean {
  const trail: Link[] = [{ node: start, links: 0 }];
  for (const { node, links } of trail) {
    const value = unwrapped(node);
    if (value.type === AST_NODE_TYPES.CallExpression && mapsOver(value.callee, origin)) {
      return true;
    }
    const next = nextLink(sourceCode, value, links);
    if (next !== undefined) {
      trail.push(next);
    }
  }
  return false;
}

export function isMappedFrom(
  sourceCode: SourceCode,
  list: TSESTree.Node,
  source: TSESTree.Node,
): boolean {
  const value = unwrapped(list);
  const origin = unwrapped(source);
  return (
    value.type === AST_NODE_TYPES.Identifier &&
    origin.type === AST_NODE_TYPES.Identifier &&
    follows(sourceCode, value, origin.name)
  );
}

function isElementEquality(
  sourceCode: SourceCode,
  callback: TSESTree.Node,
  other: string,
): boolean {
  if (!isFunction(callback) || callback.body.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const [element, index] = callback.params.map((param) => sourceCode.getText(param));
  const { left, right, operator } = callback.body;
  const sides = [sourceCode.getText(left), sourceCode.getText(right)];
  return (
    operator === '===' &&
    element !== undefined &&
    sides.includes(element) &&
    sides.includes(`${other}[${String(index)}]`)
  );
}

function comparesLengths(
  sourceCode: SourceCode,
  test: TSESTree.Node,
  names: readonly [string, string],
): boolean {
  if (test.type !== AST_NODE_TYPES.BinaryExpression || test.operator !== '===') {
    return false;
  }
  const sides = new Set([sourceCode.getText(test.left), sourceCode.getText(test.right)]);
  return sides.size === 2 && names.every((name) => sides.has(`${name}.length`));
}

function guardOf(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const { parent } = call;
  return parent.type === AST_NODE_TYPES.LogicalExpression &&
    parent.operator === '&&' &&
    parent.right === call
    ? parent.left
    : undefined;
}

export function isSequenceEquality(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  other: TSESTree.Node,
): boolean {
  const member = calledMember(call);
  const [callback] = call.arguments;
  const guard = guardOf(call);
  if (member === undefined || callback === undefined || guard === undefined) {
    return false;
  }
  const names = [sourceCode.getText(member.object), sourceCode.getText(other)] as const;
  return (
    memberName(member) === 'every' &&
    comparesLengths(sourceCode, guard, names) &&
    isElementEquality(sourceCode, callback, names[1])
  );
}

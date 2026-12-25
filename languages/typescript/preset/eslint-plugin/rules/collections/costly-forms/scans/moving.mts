import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf, contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import {
  calledMember,
  memberChain,
  memberName,
  outerOf,
  referencesName,
  repeats,
  someNode,
  unwrapped,
} from '../repeated-runs.mts';
import { writesKey } from './key-writes.mts';
import type { Comparison } from '../matches/comparison.mts';

const TAKING = new Set(['next', 'pop', 'shift']);
const POSITIONS = new Set(['findIndex', 'findLastIndex', 'indexOf']);
const POLLING = new Set<string>([
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
]);

export type Search = {
  readonly node: TSESTree.Node;
  readonly boundary: TSESTree.Node;
  readonly list: TSESTree.Node;
  readonly method: string;
};

function takes(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  loop: TSESTree.Node | undefined,
): boolean {
  const callee = node.type === AST_NODE_TYPES.CallExpression ? calledMember(node) : undefined;
  return (
    callee !== undefined &&
    TAKING.has(memberName(callee) ?? '') &&
    !(loop && declaredWithin(sourceCode, loop, callee.object))
  );
}

function someVariable(
  sourceCode: SourceCode,
  value: TSESTree.Node,
  matches: (variable: TSESLint.Scope.Variable) => boolean,
): boolean {
  return someNode(value, (child) => {
    const variable =
      child.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, child) : undefined;
    return variable !== undefined && matches(variable);
  });
}

function declaredWithin(
  sourceCode: SourceCode,
  loop: TSESTree.Node,
  value: TSESTree.Node,
): boolean {
  return someVariable(sourceCode, value, (variable) =>
    variable.defs.some((definition) => contains(loop, definition.name)),
  );
}

function awaits(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.AwaitExpression;
}

function changesEachTurn(
  sourceCode: SourceCode,
  loop: TSESTree.Node,
  value: TSESTree.Node,
): boolean {
  return someVariable(sourceCode, value, (variable) =>
    variable.defs.some(
      (definition: TSESLint.Scope.Definition) =>
        contains(loop, definition.name) ||
        variable.references.some(
          (reference) => reference.isWrite() && contains(loop, reference.identifier),
        ),
    ),
  );
}

function polls(
  sourceCode: SourceCode,
  loop: TSESTree.Node,
  { list, compared }: Search & { readonly compared: readonly TSESTree.Node[] },
): boolean {
  return (
    POLLING.has(loop.type) &&
    unwrapped(list).type !== AST_NODE_TYPES.Identifier &&
    someNode(loop, awaits) &&
    !compared.some((value) => changesEachTurn(sourceCode, loop, value))
  );
}

function heldIn(node: TSESTree.Node): string | undefined {
  const { parent } = outerOf(node);
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id.name
    : undefined;
}

function positionWaitedOn(loop: TSESTree.Node, { node, list, method }: Search): boolean {
  if (!POSITIONS.has(method)) {
    return false;
  }
  const root = memberChain(list).at(-1);
  const names = [
    heldIn(node),
    root?.type === AST_NODE_TYPES.Identifier ? root.name : undefined,
  ].filter((name) => name !== undefined);
  return someNode(
    loop,
    (child) =>
      awaits(child) && (contains(child, node) || names.some((n) => referencesName(child, n))),
  );
}

export function movesMeanwhile(
  sourceCode: SourceCode,
  search: Search,
  { keys, compared }: Comparison,
): boolean {
  const loops = ancestorsOf(search.node).filter(
    (ancestor) => !contains(ancestor, search.boundary) && repeats(ancestor),
  );
  const outermost = loops.at(-1);
  if (compared.some((value) => someNode(value, (node) => takes(sourceCode, node, outermost)))) {
    return true;
  }
  return (
    loops.slice(-1).some((last) => writesKey(sourceCode, last, { ...search, keys })) ||
    loops
      .slice(0, 1)
      .some(
        (nearest) =>
          polls(sourceCode, nearest, { ...search, compared }) || positionWaitedOn(nearest, search),
      )
  );
}

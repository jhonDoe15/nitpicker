import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { identifierName, memberRoot, nameOf } from '../../typed/node-views.mts';
import { calleeName, isFunction, literalValue } from '../../typed/syntax-views.mts';
import { chainArguments, type Call } from '../builders/chain-execution.mts';
import { pageOffsets, pageSizes, resultTarget } from './page-reads.mts';
import { isArithmeticSelfUpdate, isCounterStep } from '../paging-calls.mts';
import { namesIn, patternNames, referencedNames } from '../repeats/loop-names.mts';
import {
  descendants,
  exitsLoop,
  isIdentifierAssignment,
  type TestedLoop,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';
import { declaredBindings, takesPicked } from '../repeats/picked-items.mts';
import { startsAfterLastRow } from './last-rows.mts';
import { passNodes } from '../bounded/pass-changes.mts';

type Pass = {
  readonly loop: TestedLoop;
  readonly nodes: readonly TSESTree.Node[];
  readonly visitorKeys: VisitorKeys;
};

function raisedName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.UpdateExpression) {
    return node.operator === '++' ? identifierName(node.argument) : undefined;
  }
  if (!(isIdentifierAssignment(node) && isArithmeticSelfUpdate(node) && isCounterStep(node))) {
    return undefined;
  }
  const raises =
    node.right.type === AST_NODE_TYPES.BinaryExpression
      ? node.right.operator === '+'
      : node.operator === '+=';
  return raises ? node.left.name : undefined;
}

function declaredValue(node: TSESTree.Node, { nodes }: Pass): TSESTree.Node {
  const name = identifierName(node);
  const declarator = nodes
    .filter((each) => each.type === AST_NODE_TYPES.VariableDeclarator)
    .find(({ id }) => name !== undefined && identifierName(id) === name);
  return declarator?.init ?? node;
}

function isPageNumber(node: TSESTree.Node, counters: ReadonlySet<string>): boolean {
  const shifted =
    node.type === AST_NODE_TYPES.BinaryExpression &&
    ['+', '-'].includes(node.operator) &&
    typeof literalValue(node.right) === 'number';
  return counters.has(identifierName(shifted ? node.left : node) ?? '');
}

function countersOf({ nodes }: Pass): ReadonlySet<string> {
  return new Set(nodes.map(raisedName).filter((name) => name !== undefined));
}

function picksByNumber(call: Call, pass: Pass): boolean {
  const counters = countersOf(pass);
  return takesPicked(chainArguments(call), declaredBindings(pass.nodes), {
    picks: (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      node.computed &&
      isPageNumber(node.property, counters),
    visitorKeys: pass.visitorKeys,
  });
}

function isPageOffset(offset: TSESTree.Node, pass: Pass): boolean {
  const counters = countersOf(pass);
  const value = declaredValue(offset, pass);
  const factors =
    value.type === AST_NODE_TYPES.BinaryExpression && value.operator === '*'
      ? [value.left, value.right]
      : [value];
  return factors.some((factor) => isPageNumber(factor, counters));
}

function measuredRoot(length: TSESTree.Node): TSESTree.Node {
  const root = memberRoot(length);
  return root.type === AST_NODE_TYPES.LogicalExpression ? memberRoot(root.left) : root;
}

function measures(
  value: TSESTree.Node,
  names: ReadonlySet<string>,
  visitorKeys: VisitorKeys,
): boolean {
  return descendants(value, visitorKeys, isFunction).some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      calleeName(node) === 'length' &&
      names.has(nameOf(measuredRoot(node)) ?? ''),
  );
}

function withParts(page: readonly string[], { nodes, visitorKeys }: Pass): ReadonlySet<string> {
  const parts = nodes
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .filter(({ init }) => {
      const read = init === null ? new Set<string>() : namesIn(init, visitorKeys);
      return page.some((name) => read.has(name));
    })
    .flatMap(({ id }) => patternNames(id));
  return new Set([...page, ...parts]);
}

function sizeEndsLoop(names: ReadonlySet<string>, pass: Pass): boolean {
  const { loop, nodes, visitorKeys } = pass;
  const sizes = nodes
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .filter(({ init }) => init !== null && measures(init, names, visitorKeys))
    .flatMap(({ id }) => patternNames(id));
  function readsSize(value: TSESTree.Node): boolean {
    const read = referencedNames(value, visitorKeys);
    return measures(value, names, visitorKeys) || sizes.some((size) => read.has(size));
  }
  const test = loop.test ?? undefined;
  const flags = test === undefined ? new Set<string>() : referencedNames(test, visitorKeys);
  function endsLoop(branch: TSESTree.Node): boolean {
    return (
      exitsLoop(branch, visitorKeys) ||
      descendants(branch, visitorKeys, isFunction).some(
        (node) => isIdentifierAssignment(node) && flags.has(node.left.name),
      )
    );
  }
  return (
    (test !== undefined && readsSize(test)) ||
    nodes.some((node) => {
      if (node.type === AST_NODE_TYPES.IfStatement) {
        const branches = [node.consequent, node.alternate].filter((branch) => branch !== null);
        return readsSize(node.test) && branches.some(endsLoop);
      }
      return isIdentifierAssignment(node) && flags.has(node.left.name) && readsSize(node.right);
    })
  );
}

function walksPages(call: Call, rows: ReadonlySet<string>, pass: Pass): boolean {
  const { visitorKeys } = pass;
  const sizes = pageSizes(call, visitorKeys);
  if (sizes.some((size) => literalValue(size) === 1)) {
    return false;
  }
  const numbered = pageOffsets(call, visitorKeys).some((offset) => isPageOffset(offset, pass));
  return (
    (numbered && !picksByNumber(call, pass)) ||
    (sizes.length > 0 && startsAfterLastRow(call, rows, pass))
  );
}

export function numberedPageNames(
  call: Call,
  loop: TestedLoop,
  visitorKeys: VisitorKeys,
): readonly string[] {
  const target = resultTarget(call);
  if (target === undefined) {
    return [];
  }
  const pass = { loop, nodes: passNodes({ loop, child: loop.body }, visitorKeys), visitorKeys };
  const names = patternNames(target);
  const rows = withParts(names, pass);
  return walksPages(call, rows, pass) && sizeEndsLoop(rows, pass) ? names : [];
}

import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { identifierName, memberRoot, nameOf } from '../../typed/node-views.mts';
import { calleeName, isFunction, literalValue } from '../../typed/syntax-views.mts';
import { type Call } from '../builders/chain-execution.mts';
import { pageOffsets, pageSizes, resultTarget } from './page-reads.mts';
import { isArithmeticSelfUpdate } from '../paging-calls.mts';
import { isCountedPage } from './counted/counted-pages.mts';
import { isPageOffset, isSameAmount, type Pass, picksByNumber } from './counted/page-numbers.mts';
import { namesIn, patternNames, referencedNames } from '../repeats/loop-names.mts';
import {
  descendants,
  exitsLoop,
  isIdentifierAssignment,
  type IdentifierAssignment,
  type TestedLoop,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';
import { startsAfterLastRow } from './last-rows.mts';
import { passNodes } from '../bounded/pass-changes.mts';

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

function addedTo({ operator, left, right }: IdentifierAssignment): TSESTree.Node | undefined {
  if (operator === '+=') {
    return right;
  }
  const sum =
    right.type === AST_NODE_TYPES.BinaryExpression && right.operator === '+' ? right : undefined;
  return identifierName(sum?.left) === left.name ? sum?.right : undefined;
}

function isLengthOf(step: TSESTree.Node, rows: ReadonlySet<string>): boolean {
  return (
    step.type === AST_NODE_TYPES.MemberExpression &&
    calleeName(step) === 'length' &&
    rows.has(calleeName(measuredRoot(step)))
  );
}

function advancedBy(
  node: TSESTree.Node,
  { rows, sizes }: { readonly rows: ReadonlySet<string>; readonly sizes: readonly TSESTree.Node[] },
): string | undefined {
  if (!(isIdentifierAssignment(node) && isArithmeticSelfUpdate(node))) {
    return undefined;
  }
  const step = addedTo(node);
  const byPage =
    step !== undefined &&
    (isLengthOf(step, rows) || sizes.some((size) => isSameAmount(size, step)));
  return byPage ? node.left.name : undefined;
}

function advancedNames(call: Call, rows: ReadonlySet<string>, pass: Pass): ReadonlySet<string> {
  const sizes = pageSizes(call, pass.visitorKeys);
  return new Set(
    pass.nodes
      .map((node) => advancedBy(node, { rows, sizes }))
      .filter((name) => name !== undefined),
  );
}

function walksPages(call: Call, rows: ReadonlySet<string>, pass: Pass): boolean {
  const { visitorKeys } = pass;
  const sizes = pageSizes(call, visitorKeys);
  if (sizes.some((size) => literalValue(size) === 1)) {
    return false;
  }
  const advanced = advancedNames(call, rows, pass);
  const numbered = pageOffsets(call, visitorKeys).some(
    (offset) => isPageOffset(offset, pass) || advanced.has(identifierName(offset) ?? ''),
  );
  return (
    (numbered && !picksByNumber(call, pass, advanced)) ||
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
  return walksPages(call, rows, pass) && (sizeEndsLoop(rows, pass) || isCountedPage(call, pass))
    ? names
    : [];
}

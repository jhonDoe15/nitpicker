import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  calledMember,
  memberName,
  someNode,
} from '../../collections/costly-forms/repeated-runs.mts';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { unwrapped } from '../../typed/syntax-views.mts';

const KEEPING_STEPS = new Set(['map', 'slice', 'toReversed', 'toSorted']);
const RESIZING_STEPS = new Set(['pop', 'push', 'shift', 'splice', 'unshift']);
const LEAVING = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ContinueStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

function sourceOf(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  if (value.type !== AST_NODE_TYPES.Identifier) {
    return value;
  }
  const definition = variableNamed(sourceCode, value)?.defs[0];
  const declarator = definition?.node;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.parent.kind === 'const' &&
    declarator.init !== null
    ? unwrapped(declarator.init)
    : value;
}

function filterOf(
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

function derivedFrom(sourceCode: SourceCode, first: TSESTree.Node, second: TSESTree.Node): boolean {
  return initializerReads(sourceCode, first, second) || initializerReads(sourceCode, second, first);
}

function filterText(sourceCode: SourceCode, call: TSESTree.CallExpression): string {
  return call.arguments
    .map((argument) => sourceCode.getText(argument).replaceAll(/\s+/gu, ''))
    .join();
}

function leaves(statement: TSESTree.Statement): boolean {
  const last = statement.type === AST_NODE_TYPES.BlockStatement ? statement.body.at(-1) : statement;
  return last !== undefined && LEAVING.has(last.type);
}

type Lists = readonly [Variable, Variable];
type Variable = NonNullable<ReturnType<typeof variableNamed>>;

function measured(sourceCode: SourceCode, side: TSESTree.Node): Variable | undefined {
  const value = unwrapped(side);
  return value.type === AST_NODE_TYPES.MemberExpression &&
    memberName(value) === 'length' &&
    value.object.type === AST_NODE_TYPES.Identifier
    ? variableNamed(sourceCode, value.object)
    : undefined;
}

function lengthsDiffer(sourceCode: SourceCode, test: TSESTree.Node, lists: Lists): boolean {
  if (test.type === AST_NODE_TYPES.LogicalExpression) {
    return (
      test.operator === '||' &&
      (lengthsDiffer(sourceCode, test.left, lists) || lengthsDiffer(sourceCode, test.right, lists))
    );
  }
  if (test.type !== AST_NODE_TYPES.BinaryExpression || !['!=', '!=='].includes(test.operator)) {
    return false;
  }
  const left = measured(sourceCode, test.left);
  const right = measured(sourceCode, test.right);
  const [first, second] = lists;
  return (left === first && right === second) || (left === second && right === first);
}

function statementsBefore(node: TSESTree.Node): readonly TSESTree.Node[] {
  const { parent } = node;
  if (!parent) {
    return [];
  }
  const siblings: readonly TSESTree.Node[] =
    parent.type === AST_NODE_TYPES.BlockStatement || parent.type === AST_NODE_TYPES.Program
      ? parent.body
      : parent.type === AST_NODE_TYPES.SwitchCase
        ? parent.consequent
        : [];
  return [...siblings.slice(0, Math.max(siblings.indexOf(node), 0)), ...statementsBefore(parent)];
}

function resizes(identifier: TSESTree.Node): boolean {
  const member = identifier.parent;
  if (member?.type !== AST_NODE_TYPES.MemberExpression || member.object !== identifier) {
    return false;
  }
  const name = memberName(member) ?? '';
  const user = member.parent;
  return (
    (RESIZING_STEPS.has(name) && user.type === AST_NODE_TYPES.CallExpression) ||
    (name === 'length' && user.type === AST_NODE_TYPES.AssignmentExpression && user.left === member)
  );
}

function changedWithin(lists: Lists, from: number, to: number): boolean {
  return lists
    .flatMap((list) => list.references)
    .some(
      (reference) =>
        reference.identifier.range[0] >= from &&
        reference.identifier.range[0] < to &&
        (reference.isWrite() || resizes(reference.identifier)),
    );
}

function lengthsChecked(
  sourceCode: SourceCode,
  first: TSESTree.Node,
  second: TSESTree.Node,
  at: TSESTree.Node,
): boolean {
  const names = [unwrapped(first), unwrapped(second)];
  const [left, right] = names.map((name) =>
    name.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, name) : undefined,
  );
  if (left === undefined || right === undefined) {
    return false;
  }
  return statementsBefore(at).some(
    (statement) =>
      statement.type === AST_NODE_TYPES.IfStatement &&
      leaves(statement.consequent) &&
      lengthsDiffer(sourceCode, statement.test, [left, right]) &&
      !changedWithin([left, right], statement.range[1], at.range[1]),
  );
}

export function filteredOneSide(
  sourceCode: SourceCode,
  first: TSESTree.Node,
  second: TSESTree.Node,
  at: TSESTree.Node,
): TSESTree.Node | undefined {
  if (derivedFrom(sourceCode, first, second) || lengthsChecked(sourceCode, first, second, at)) {
    return undefined;
  }
  const firstFilter = filterOf(sourceCode, first);
  const secondFilter = filterOf(sourceCode, second);
  if (firstFilter === undefined) {
    return secondFilter === undefined ? undefined : second;
  }
  if (secondFilter === undefined) {
    return first;
  }
  const same =
    firstFilter === secondFilter ||
    filterText(sourceCode, firstFilter) === filterText(sourceCode, secondFilter);
  return same ? undefined : first;
}

const TABLE_NAME = /^[A-Z][A-Z\d_]*$/u;

export function isFixedTable(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    (value.type === AST_NODE_TYPES.Identifier && TABLE_NAME.test(value.name)) ||
    sourceOf(sourceCode, value).type === AST_NODE_TYPES.ArrayExpression
  );
}
